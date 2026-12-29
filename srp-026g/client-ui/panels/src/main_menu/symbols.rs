use super::*;

pub const BUTTON_BAR_MENU: Panel = Panel {
    name: "ButtonBarMenu",
    base: "survarium.controls.ButtonBarSelect",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod check_box_skinned_graphic {
    use super::*;
    pub const CHECK_BOX_SKINNED_GRAPHIC: Panel = Panel {
        name: "CheckBoxSkinnedGraphic",
        base: "scaleform.clik.controls.CheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.CheckBox", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod check_box_skinned_mult {
    use super::*;
    pub const CHECK_BOX_SKINNED_MULT: Panel = Panel {
        name: "CheckBoxSkinnedMult",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.UnfocusedCheckBox", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod check_box_skinned_short {
    use super::*;
    pub const CHECK_BOX_SKINNED_SHORT: Panel = Panel {
        name: "CheckBoxSkinnedShort",
        base: "scaleform.clik.controls.CheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "preventAutosizing", Flag(true))?;
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.CheckBox", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub const DEFAULT_BUTTON_BAR_CHAT: Panel = Panel {
    name: "DefaultButtonBarChat",
    base: "scaleform.clik.controls.ButtonBar",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod dropdown_menu_skinned {
    use super::*;
    pub const DROPDOWN_MENU_SKINNED: Panel = Panel {
        name: "DropdownMenuSkinned",
        base: "survarium.controls.DropdownMenuStyled",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame41", frame41),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame41(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.DropdownMenuStyled", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(40.0),
                u.get(this, "frame41")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod dropdown_menu_skinned_label {
    use super::*;
    pub const DROPDOWN_MENU_SKINNED_LABEL: Panel = Panel {
        name: "DropdownMenuSkinnedLabel",
        base: "survarium.controls.DropdownMenuStyled",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame41", frame41),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame41(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.DropdownMenuStyled", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(40.0),
                u.get(this, "frame41")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod eq_button {
    use super::*;
    pub const EQ_BUTTON: Panel = Panel {
        name: "EqButton",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame4", frame4),
            Method("frame8", frame8),
            Method("frame12", frame12),
            Method("frame22", frame22),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame4(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame8(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame12(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame22(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(3.0),
                u.get(this, "frame4")?,
                Number(7.0),
                u.get(this, "frame8")?,
                Number(11.0),
                u.get(this, "frame12")?,
                Number(21.0),
                u.get(this, "frame22")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod filter_inventory_list {
    use super::*;
    pub const FILTER_INVENTORY_LIST: Panel = Panel {
        name: "FilterInventoryList",
        base: "survarium.controls.TileListFosused",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.TileListFosused", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub const FONT_TB: Panel = Panel {
    name: "FontTB",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod hint_line_pattern {
    use super::*;
    pub const HINT_LINE_PATTERN: Panel = Panel {
        name: "HintLinePattern",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(1.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(2.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod inventory_tab_button {
    use super::*;
    pub const INVENTORY_TAB_BUTTON: Panel = Panel {
        name: "InventoryTabButton",
        base: "survarium.buttons.ButtonNoResize",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame41", frame41),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame61", frame61),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame41(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame61(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonNoResize", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(40.0),
                u.get(this, "frame41")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(60.0),
                u.get(this, "frame61")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod inventory_toggle_button {
    use super::*;
    pub const INVENTORY_TOGGLE_BUTTON: Panel = Panel {
        name: "InventoryToggleButton",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod inventory_toggle_button_bind {
    use super::*;
    pub const INVENTORY_TOGGLE_BUTTON_BIND: Panel = Panel {
        name: "InventoryToggleButton_bind",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame31", frame31),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame31(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(30.0),
                u.get(this, "frame31")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod main_menu {
    use super::*;
    pub const MAIN_MENU: Panel = Panel {
        name: "MainMenu",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("action_select", Kind::Reference),
            Field("settings_window", Kind::Reference),
            Field("layout", Kind::Reference),
            Field("messId", Kind::Int),
            Method("init", init),
            Method("onStartKeybind", on_start_keybind),
            Method("show_settings", show_settings),
            Method("set_labels", set_labels),
            Method("set_values", set_values),
            Method("set_value", set_value),
            Method("set_data_provider", set_data_provider),
            Method("set_settings", set_settings),
            Method("set_options", set_options),
            Method("srp_language", srp_language),
            Method("srp_check_option", srp_check_option),
            Method("srp_slider_option", srp_slider_option),
            Method("srp_mic_test", srp_mic_test),
            Method("srp_microphone", srp_microphone),
            Method("srp_keys", srp_keys),
            Method("srp_weapon_view_texts", srp_weapon_view_texts),
            Method("srp_hud_texts", srp_hud_texts),
            Method("handle_promo_key_validation", handle_promo_key_validation),
            Method("set_keybindings", set_keybindings),
            Method("set_keybind", set_keybind),
            Method("show_reassign_message", show_reassign_message),
            Method("end_keybind", end_keybind),
            Method("setlayout", setlayout),
            Method("onStageResize", on_stage_resize),
            Method("onKeyDownK", on_key_down_k),
        ],
        start: None,
        create: Some(build),
    };

    fn init(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "addChild", &[u.get(this, "action_select")?])?;
        u.send(this, "addChild", &[u.get(this, "settings_window")?])?;
        u.set(u.get(this, "settings_window")?, "visible", Flag(false))?;
        let v_spr = u.construct(u.class("Sprite")?, &[])?;
        u.send(u.get(this, "stage")?, "addChild", &[v_spr])?;
        u.send(
            u.class("survarium.controls.Message")?,
            "initStage",
            &[v_spr],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "registerBackground",
            &[u.class("BackBlack")?],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "registerMessage",
            &[u.text("apply"), u.class("survarium.messages.MessageApply")?],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "registerMessage",
            &[
                u.text("reassign"),
                u.class("survarium.messages.MessageReassign")?,
            ],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "registerMessage",
            &[
                u.text("applySettings"),
                u.class("survarium.messages.MessageApplySettings")?,
            ],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "registerMessage",
            &[u.text("enterKeyBind"), u.class("MessageEnterAnyKey")?],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "registerMessage",
            &[u.text("promo"), u.class("SrvMessageEnterPromo")?],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
                u.get(this, "onKeyDownK")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("startBindKey"),
                u.get(this, "onStartKeybind")?,
                Flag(true),
            ],
        )?;
        u.send(this, "setlayout", &[])?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onStageResize")?,
            ],
        )?;
        u.send(this, "onStageResize", &[])?;
        Ok(Undefined)
    }

    fn on_start_keybind(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let edata = u.coerce(
            if (u.truth(u.get(e, "target")?)) && (u.truth(u.path(e, &["target", "data"])?)) {
                u.path(e, &["target", "data", "label"])?
            } else {
                u.text("nun")
            },
            Kind::String,
        );
        u.set(
            this,
            "messId",
            u.send(
                u.cast(
                    u.send(
                        u.class("survarium.controls.Message")?,
                        "showMessage",
                        &[
                            u.text("enterKeyBind"),
                            u.record(&[
                                (
                                    "textLabel",
                                    u.send(
                                        u.class("survarium.menu.Settings")?,
                                        "get_label",
                                        &[u.text("bind_text")],
                                    )?,
                                ),
                                ("textActionLabel", edata),
                            ]),
                        ],
                    )?,
                    u.class("survarium.messages.MessageBase")?,
                ),
                "getMessageId",
                &[],
            )?,
        )?;
        Ok(Undefined)
    }

    fn show_settings(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(bool) {
            u.set(u.get(this, "settings_window")?, "visible", Flag(true))?;
            u.set(u.get(this, "action_select")?, "visible", Flag(false))?;
        } else {
            u.send(u.get(this, "settings_window")?, "hide", &[])?;
            u.set(u.get(this, "action_select")?, "visible", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn set_labels(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "settings_window")?, "setLabels", &[value])?;
        Ok(Undefined)
    }

    fn set_values(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Value::arg(args, 1);
        let is_default = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(true))));
        u.send(
            u.get(this, "settings_window")?,
            "setValues",
            &[index, value, is_default],
        )?;
        Ok(Undefined)
    }

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let value = Number(u.number(Value::arg(args, 2)));
        let is_default = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(true))));
        u.send(
            u.get(this, "settings_window")?,
            "setValue",
            &[index, id, value, is_default],
        )?;
        Ok(Undefined)
    }

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let value = Value::arg(args, 2);
        u.send(
            u.get(this, "settings_window")?,
            "setDataProvider",
            &[index, id, value],
        )?;
        Ok(Undefined)
    }

    fn set_settings(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let value = Value::arg(args, 1);
        u.send(
            u.get(this, "settings_window")?,
            "setSettings",
            &[index, value],
        )?;
        Ok(Undefined)
    }

    fn set_options(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let promo = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        u.send(u.get(this, "action_select")?, "setData", &[value, promo])?;
        Ok(Undefined)
    }

    fn srp_language(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());
        u.send(u.get(this, "settings_window")?, "setLanguage", &[values])?;
        Ok(Undefined)
    }

    fn srp_check_option(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());
        u.send(u.get(this, "settings_window")?, "setCheckOption", &[values])?;
        Ok(Undefined)
    }

    fn srp_slider_option(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());
        u.send(
            u.get(this, "settings_window")?,
            "setSliderOption",
            &[values],
        )?;
        Ok(Undefined)
    }

    fn srp_mic_test(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(u.get(this, "settings_window")?, "setMicTest", &[text])?;
        Ok(Undefined)
    }

    fn srp_microphone(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());
        u.send(u.get(this, "settings_window")?, "setMicrophone", &[values])?;
        Ok(Undefined)
    }

    fn srp_keys(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let table = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(u.get(this, "settings_window")?, "setBindingKeys", &[table])?;
        Ok(Undefined)
    }

    fn srp_weapon_view_texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());
        u.send(
            u.get(this, "settings_window")?,
            "setWeaponViewTexts",
            &[values],
        )?;
        Ok(Undefined)
    }

    fn srp_hud_texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = u.list(args.get(0..).unwrap_or_default());
        u.send(u.get(this, "settings_window")?, "setHudTexts", &[values])?;
        Ok(Undefined)
    }

    fn handle_promo_key_validation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        let text = u.coerce(Value::arg(args, 1), Kind::String);
        u.send(
            u.get(this, "action_select")?,
            "handlePromoKeyValidation",
            &[value, text],
        )?;
        Ok(Undefined)
    }

    fn set_keybindings(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(u.get(this, "settings_window")?, "setKeybindings", &[value])?;
        Ok(Undefined)
    }

    fn set_keybind(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let char = u.coerce(Value::arg(args, 1), Kind::String);
        let is_default = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(true))));
        u.send(
            u.get(this, "settings_window")?,
            "setKeybind",
            &[value, char, is_default],
        )?;
        Ok(Undefined)
    }

    fn show_reassign_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "stage")?, "focus", Null)?;
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[
                u.text("reassign"),
                u.record(&[
                    ("text", value),
                    (
                        "label_ok",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("button_ok")],
                        )?,
                    ),
                    (
                        "label_cancel",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("button_cancel")],
                        )?,
                    ),
                ]),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn end_keybind(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CANCEL")?])?],
        )?;
        if !u.equals(u.get(this, "messId")?, Number(-1.0)) {
            u.send(
                u.class("survarium.controls.Message")?,
                "close",
                &[u.get(this, "messId")?],
            )?;
            u.set(this, "messId", Number(-1.0))?;
        }
        Ok(Undefined)
    }

    fn setlayout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "action_select")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["action_select", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["action_select", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["action_select", "layoutData"])?,
            "offsetV",
            Number(0.0),
        )?;
        u.set(
            u.path(this, &["action_select", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            u.get(this, "settings_window")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["settings_window", "layoutData"])?,
            "alignV",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["settings_window", "layoutData"])?,
            "alignH",
            u.text("center"),
        )?;
        u.set(
            u.path(this, &["settings_window", "layoutData"])?,
            "offsetV",
            Number(0.0),
        )?;
        u.set(
            u.path(this, &["settings_window", "layoutData"])?,
            "offsetH",
            Number(0.0),
        )?;
        u.set(
            this,
            "layout",
            u.construct(u.class("scaleform.clik.layout.Layout")?, &[])?,
        )?;
        u.set(u.get(this, "layout")?, "tiedToStageSize", Flag(true))?;
        u.send(this, "addChild", &[u.get(this, "layout")?])?;
        Ok(Undefined)
    }

    fn on_stage_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let w = Number(u.number(u.path(this, &["stage", "stageWidth"])?));
        let h = Number(u.number(u.path(this, &["stage", "stageHeight"])?));
        let mut factor = Number(u.number(
            if u.compare(
                Number((u.number(w)) / (u.number(h))),
                Number(1.85),
                Comparison::Less,
            ) {
                Number((u.number(w)) / (1920.0))
            } else {
                Number((u.number(h)) / (1080.0))
            },
        ));
        if !(u.compare(factor, Number(1.0), Comparison::Greater)) {
            factor = Number(1.0);
        }
        u.set(this, "scaleX", u.set(this, "scaleY", factor)?)?;
        u.send(
            u.class("survarium.controls.Message")?,
            "setScaleFactor",
            &[factor],
        )?;
        u.send(u.get(this, "layout")?, "setScaleFactor", &[factor])?;
        Ok(Undefined)
    }

    fn on_key_down_k(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        let mc: Value;
        if u.equals(u.get(e, "keyCode")?, u.get(u.class("Keyboard")?, "ESCAPE")?) {
            mc = u.cast(
                u.send(
                    u.get(this, "stage")?,
                    "getChildByName",
                    &[u.text("screenAdjust")],
                )?,
                u.class("MovieClip")?,
            );
            if !u.equals(
                u.send(u.class("survarium.controls.Message")?, "isAnyMessage", &[])?,
                Number(-1.0),
            ) {
                u.send(
                    u.class("survarium.controls.Message")?,
                    "close",
                    &[u.send(u.class("survarium.controls.Message")?, "isAnyMessage", &[])?],
                )?;
            } else if (u.truth(mc)) && (u.truth(u.get(mc, "visible")?)) {
                u.send(mc, "btn_set_action", &[])?;
            } else if u.truth(u.path(this, &["settings_window", "visible"])?) {
                if !(u.truth(u.send(u.get(this, "settings_window")?, "closePanel", &[])?)) {
                    u.send(this, "show_settings", &[Flag(false)])?;
                }
            } else {
                u.send(u.get(this, "action_select")?, "simButton", &[Number(0.0)])?;
            }
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "action_select",
            u.construct(u.class("SrvActionMenu")?, &[])?,
        )?;
        u.set(
            this,
            "settings_window",
            u.construct(u.class("SrvSettingsWndow")?, &[])?,
        )?;
        u.set(this, "messId", Number(-1.0))?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "init", &[])?;
        Ok(Undefined)
    }
}

pub const MC_MEESAGE_BACKGROUND_01: Panel = Panel {
    name: "McMeesageBackground_01",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod message_button {
    use super::*;
    pub const MESSAGE_BUTTON: Panel = Panel {
        name: "MessageButton",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub const MESSAGE_ENTER_ANY_KEY: Panel = Panel {
    name: "MessageEnterAnyKey",
    base: "survarium.messages.MessagePressKeybind",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod message_paper_background {
    use super::*;
    pub const MESSAGE_PAPER_BACKGROUND: Panel = Panel {
        name: "MessagePaperBackground",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod message_small_background2 {
    use super::*;
    pub const MESSAGE_SMALL_BACKGROUND2: Panel = Panel {
        name: "MessageSmallBackground2",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod message_thin_background {
    use super::*;
    pub const MESSAGE_THIN_BACKGROUND: Panel = Panel {
        name: "MessageThinBackground",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub const MESSAGE_WHITE_BACKGROUND: Panel = Panel {
    name: "MessageWhiteBackground",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod option_stepper_arrow2 {
    use super::*;
    pub const OPTION_STEPPER_ARROW2: Panel = Panel {
        name: "OptionStepper_Arrow2",
        base: "survarium.buttons.ButtonOver",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "preventAutosizing", Flag(true))?;
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonOver", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod option_stepper_cyclic {
    use super::*;
    pub const OPTION_STEPPER_CYCLIC: Panel = Panel {
        name: "OptionStepperCyclic",
        base: "survarium.controls.OptionStepperCyclic",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.OptionStepperCyclic", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod option_stepper_cyclic2 {
    use super::*;
    pub const OPTION_STEPPER_CYCLIC2: Panel = Panel {
        name: "OptionStepperCyclic2",
        base: "survarium.controls.OptionStepperCyclic",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.OptionStepperCyclic", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod option_stepper_srv_big2 {
    use super::*;
    pub const OPTION_STEPPER_SRV_BIG2: Panel = Panel {
        name: "OptionStepperSrvBig2",
        base: "survarium.controls.NumericStepperSrv",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.NumericStepperSrv", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod setings_button {
    use super::*;
    pub const SETINGS_BUTTON: Panel = Panel {
        name: "SetingsButton",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod slider_thumb {
    use super::*;
    pub const SLIDER_THUMB: Panel = Panel {
        name: "sliderThumb",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "preventAutosizing", Flag(true))?;
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod slider_track {
    use super::*;
    pub const SLIDER_TRACK: Panel = Panel {
        name: "sliderTrack",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod slider_track_sel {
    use super::*;
    pub const SLIDER_TRACK_SEL: Panel = Panel {
        name: "sliderTrackSel",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod srp_accel {
    use super::*;
    pub const SRP_ACCEL: Panel = Panel {
        name: "SrpAccel",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("SPEED", Kind::Number),
            Field("MOST", Kind::Number),
            Field("HEIGHT", Kind::Number),
            Field("TICK", Kind::Number),
            Field("INK", Kind::Uint),
            Field("ACCENT", Kind::Uint),
            Field("GREYED", Kind::Number),
            Method("decimals", decimals),
            Method("tenths", tenths),
        ],
        instance: &[
            Field("rate", Kind::Reference),
            Field("start", Kind::Reference),
            Field("limit", Kind::Reference),
            Field("sliders", Kind::Reference),
            Field("content", Kind::Reference),
            Field("curve", Kind::Reference),
            Field("flat", Kind::Reference),
            Field("tip", Kind::Reference),
            Read("controls", get_controls),
            Method("owns", owns),
            Method("named", named),
            Method("place", place),
            Method("answer", answer),
            Method("pending", pending),
            Method("save", save),
            Method("revert", revert),
            Method("toDefault", to_default),
            Read("visible", get_visible),
            Method("layout", layout),
            Method("changed", changed),
            Read("across", get_across),
            Method("draw", draw),
            Method("shown", shown),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_controls(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.list(&[
            u.path(this, &["rate", "slider"])?,
            u.path(this, &["start", "slider"])?,
            u.path(this, &["limit", "slider"])?,
        ]))
    }

    fn owns(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(!u.send(this, "named", &[name])?.missing()))
    }

    fn named(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let mut one: Value;
        {
            let iteration_values = u.get(this, "sliders")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                one = u.at(iteration_values, key_of)?;
                if u.equals(u.get(one, "name")?, name) {
                    return Ok(one);
                }
            }
        }
        Ok(Null)
    }

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut one: Value;
        let mut part: Value;
        {
            let iteration_values = u.get(this, "sliders")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                one = u.at(iteration_values, key_of)?;
                u.send(one, "place", &[])?;
            }
        }
        {
            let iteration_values = u.list(&[
                u.get(this, "curve")?,
                u.get(this, "flat")?,
                u.get(this, "tip")?,
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                part = u.at(iteration_values, key_of)?;
                u.send(
                    u.get(this, "content")?,
                    "setChildIndex",
                    &[
                        part,
                        Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
                    ],
                )?;
            }
        }
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        u.send(
            u.send(this, "named", &[u.at(values, Number(0.0))?])?,
            "answer",
            &[values],
        )?;
        if (u.equals(u.at(values, Number(0.0))?, u.path(this, &["rate", "name"])?))
            && (!u.equals(u.path(this, &["rate", "tip"])?, u.text("")))
        {
            u.send(
                u.class("SrpRendererChoice")?,
                "hint",
                &[u.get(this, "tip")?, u.path(this, &["rate", "tip"])?],
            )?;
        }
        u.send(this, "changed", &[])?;
        Ok(Undefined)
    }

    fn pending(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let mut one: Value;
        {
            let iteration_values = u.get(this, "sliders")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                one = u.at(iteration_values, key_of)?;
                if u.equals(u.get(one, "slider")?, control) {
                    return Ok(Flag(u.truth(u.get(one, "pending")?)));
                }
            }
        }
        Ok(Flag(false))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut one: Value;
        {
            let iteration_values = u.get(this, "sliders")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                one = u.at(iteration_values, key_of)?;
                u.send(one, "save", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut one: Value;
        {
            let iteration_values = u.get(this, "sliders")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                one = u.at(iteration_values, key_of)?;
                u.send(one, "revert", &[])?;
            }
        }
        u.send(this, "changed", &[])?;
        Ok(Undefined)
    }

    fn to_default(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut one: Value;
        {
            let iteration_values = u.get(this, "sliders")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                one = u.at(iteration_values, key_of)?;
                u.send(one, "toDefault", &[])?;
            }
        }
        u.send(this, "changed", &[])?;
        Ok(Undefined)
    }

    fn get_visible(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = u.path(this, &["rate", "visible"])?;
                if !u.truth(test) {
                    test
                } else {
                    u.path(this, &["start", "visible"])?
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["limit", "visible"])?
            }
        })))
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let heading = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let top = Number(u.number(Value::arg(args, 2)));
        let gap = Number(u.number(Value::arg(args, 3)));
        let slider_top = Number(u.number(Value::arg(args, 4)));

        let mut one: Value;

        u.send(
            u.class("SrpLanguage")?,
            "restyle",
            &[u.path(this, &["rate", "slider", "textField"])?, heading],
        )?;
        let mut y = Number(u.number(top));
        {
            let iteration_values = u.get(this, "sliders")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                one = u.at(iteration_values, key_of)?;
                u.set(
                    u.get(one, "slider")?,
                    "x",
                    Number(
                        (u.number(x))
                            - (u.number(u.path(this, &["rate", "slider", "textField", "x"])?)),
                    ),
                )?;
                u.set(u.get(one, "slider")?, "y", u.plus(y, slider_top))?;
                y = Number(u.number(u.plus(
                    u.get(
                        u.send(
                            u.get(one, "slider")?,
                            "getBounds",
                            &[u.get(this, "content")?],
                        )?,
                        "bottom",
                    )?,
                    gap,
                )));
            }
        }
        let label = u.path(this, &["rate", "slider", "textField"])?;
        let label_box = u.send(label, "getBounds", &[u.get(this, "content")?])?;
        u.set(u.get(this, "tip")?, "x", u.get(label_box, "x")?)?;
        u.set(u.get(this, "tip")?, "y", u.get(label_box, "y")?)?;
        let g = u.path(this, &["tip", "graphics"])?;
        u.send(g, "clear", &[])?;
        u.send(g, "beginFill", &[Number(0.0), Number(0.0)])?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.plus(
                    u.send(u.class("Math")?, "ceil", &[u.get(label, "textWidth")?])?,
                    Number(6.0),
                ),
                u.get(label_box, "height")?,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.set(
            u.get(this, "curve")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    u.path(this, &["limit", "slider", "x"])?,
                    u.path(this, &["limit", "slider", "slider", "x"])?,
                )],
            )?,
        )?;
        u.set(
            u.get(this, "curve")?,
            "y",
            u.send(u.class("Math")?, "round", &[u.plus(y, gap)])?,
        )?;
        u.send(this, "draw", &[])?;
        Ok(Number(u.number(u.plus(
            u.path(this, &["curve", "y"])?,
            u.get(u.class("SrpAccel")?, "HEIGHT")?,
        ))))
    }

    fn changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let off = Flag(u.compare(
            u.path(this, &["rate", "slider", "selectedIndex"])?,
            Number(0.0),
            Comparison::LessEqual,
        ));
        u.set(u.get(this, "start")?, "greyed", off)?;
        u.set(u.get(this, "limit")?, "greyed", off)?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn get_across(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let value = u.send(
            u.path(this, &["limit", "slider", "textFieldValue"])?,
            "getBounds",
            &[u.path(this, &["limit", "slider"])?],
        )?;
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                (u.number(u.get(value, "right")?))
                    - (u.number(u.path(this, &["limit", "slider", "slider", "x"])?)),
            )],
        )?)))
    }

    fn draw_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let speed = Number(u.number(Value::arg(args, 0)));
        Ok(Number(u.number(u.plus(
            u.get(outer, "left")?,
            Number(
                (((u.number(u.get(outer, "right")?)) - (u.number(u.get(outer, "left")?)))
                    * (u.number(u.send(
                        u.class("Math")?,
                        "min",
                        &[speed, u.get(u.class("SrpAccel")?, "SPEED")?],
                    )?)))
                    / (u.number(u.get(u.class("SrpAccel")?, "SPEED")?)),
            ),
        ))))
    }

    fn draw_callback_2(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let gain = Number(u.number(Value::arg(args, 0)));
        Ok(Number(
            (u.number(u.get(outer, "bottom")?))
                - ((((u.number(u.get(outer, "bottom")?)) - (u.number(u.get(outer, "top")?)))
                    * ((u.number(gain)) - (1.0)))
                    / ((u.number(u.get(u.class("SrpAccel")?, "MOST")?)) - (1.0))),
        ))
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("left", Number(f64::NAN)),
            ("right", Number(f64::NAN)),
            ("top", Number(f64::NAN)),
            ("bottom", Number(f64::NAN)),
        ]);

        let width = Number(u.number(u.get(this, "across")?));
        let g = u.path(this, &["curve", "graphics"])?;
        u.send(g, "clear", &[])?;
        u.send(
            g,
            "lineStyle",
            &[
                Number(1.0),
                u.get(u.class("SrpAccel")?, "INK")?,
                Number(0.2),
                Flag(true),
            ],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.5),
                Number(0.5),
                Number((u.number(width)) - (1.0)),
                Number((u.number(u.get(u.class("SrpAccel")?, "HEIGHT")?)) - (1.0)),
            ],
        )?;
        u.set(scope, "left", u.get(u.class("SrpAccel")?, "PAD")?)?;
        u.set(
            scope,
            "right",
            Number((u.number(width)) - (u.number(u.get(u.class("SrpAccel")?, "PAD")?))),
        )?;
        u.set(scope, "top", u.get(u.class("SrpAccel")?, "PAD")?)?;
        u.set(
            scope,
            "bottom",
            Number(
                (u.number(u.get(u.class("SrpAccel")?, "HEIGHT")?))
                    - (u.number(u.get(u.class("SrpAccel")?, "PAD")?)),
            ),
        )?;
        u.send(
            g,
            "lineStyle",
            &[
                Number(1.0),
                u.get(u.class("SrpAccel")?, "INK")?,
                Number(0.45),
                Flag(true),
            ],
        )?;
        u.send(g, "moveTo", &[u.get(scope, "left")?, u.get(scope, "top")?])?;
        u.send(
            g,
            "lineTo",
            &[u.get(scope, "left")?, u.get(scope, "bottom")?],
        )?;
        u.send(
            g,
            "lineTo",
            &[u.get(scope, "right")?, u.get(scope, "bottom")?],
        )?;
        let a = Number(u.number(u.path(this, &["rate", "slider", "selectedIndex"])?));
        let from = Number(u.number(u.path(this, &["start", "slider", "selectedIndex"])?));
        let most = Number(u.number(u.path(this, &["limit", "slider", "selectedIndex"])?));
        let at_speed = u.bind(scope, draw_callback);
        let at_gain = u.bind(scope, draw_callback_2);
        if u.compare(from, Number(0.0), Comparison::Greater) {
            u.send(
                g,
                "moveTo",
                &[u.call(at_speed, &[from])?, u.get(scope, "bottom")?],
            )?;
            u.send(
                g,
                "lineTo",
                &[
                    u.call(at_speed, &[from])?,
                    Number(
                        (u.number(u.get(scope, "bottom")?))
                            - (u.number(u.get(u.class("SrpAccel")?, "TICK")?)),
                    ),
                ],
            )?;
        }
        let knee = Number(u.number(if u.compare(a, Number(0.0), Comparison::Greater) {
            u.plus(from, Number(((u.number(most)) - (1.0)) / (u.number(a))))
        } else {
            u.get(u.class("SrpAccel")?, "SPEED")?
        }));
        u.send(
            g,
            "lineStyle",
            &[
                Number(1.5),
                u.get(u.class("SrpAccel")?, "ACCENT")?,
                Number(1.0),
            ],
        )?;
        u.send(
            g,
            "moveTo",
            &[u.get(scope, "left")?, u.get(scope, "bottom")?],
        )?;
        u.send(
            g,
            "lineTo",
            &[u.call(at_speed, &[from])?, u.get(scope, "bottom")?],
        )?;
        if u.compare(
            knee,
            u.get(u.class("SrpAccel")?, "SPEED")?,
            Comparison::Less,
        ) {
            u.send(
                g,
                "lineTo",
                &[u.call(at_speed, &[knee])?, u.call(at_gain, &[most])?],
            )?;
            u.send(
                g,
                "lineTo",
                &[u.get(scope, "right")?, u.call(at_gain, &[most])?],
            )?;
        } else {
            u.send(
                g,
                "lineTo",
                &[
                    u.get(scope, "right")?,
                    u.call(
                        at_gain,
                        &[u.plus(
                            Number(1.0),
                            Number(
                                (u.number(a))
                                    * (u.number(u.send(
                                        u.class("Math")?,
                                        "max",
                                        &[
                                            Number(0.0),
                                            Number(
                                                (u.number(u.get(u.class("SrpAccel")?, "SPEED")?))
                                                    - (u.number(from)),
                                            ),
                                        ],
                                    )?)),
                            ),
                        )],
                    )?,
                ],
            )?;
        }
        u.set(
            u.get(this, "curve")?,
            "alpha",
            if u.compare(a, Number(0.0), Comparison::Greater) {
                Number(1.0)
            } else {
                u.get(u.class("SrpAccel")?, "GREYED")?
            },
        )?;
        u.set(
            u.get(this, "flat")?,
            "text",
            u.send(u.class("SrpMouseSlider")?, "times", &[most])?,
        )?;
        u.set(
            u.get(this, "flat")?,
            "x",
            Number(
                (u.number(u.plus(u.path(this, &["curve", "x"])?, u.get(scope, "right")?)))
                    - (u.number(u.path(this, &["flat", "width"])?)),
            ),
        )?;
        let flat_y = Number(u.number(u.call(at_gain, &[most])?));
        u.set(
            u.get(this, "flat")?,
            "y",
            u.plus(
                u.path(this, &["curve", "y"])?,
                if u.compare(
                    Number((u.number(flat_y)) - (u.number(u.path(this, &["flat", "height"])?))),
                    Number(0.0),
                    Comparison::GreaterEqual,
                ) {
                    u.plus(
                        Number((u.number(flat_y)) - (u.number(u.path(this, &["flat", "height"])?))),
                        Number(2.0),
                    )
                } else {
                    u.plus(flat_y, Number(1.0))
                },
            ),
        )?;
        u.set(u.get(this, "flat")?, "visible", {
            let test = {
                let test = u.get(this, "visible")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(a, Number(0.0), Comparison::Greater))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    knee,
                    u.get(u.class("SrpAccel")?, "SPEED")?,
                    Comparison::Less,
                ))
            }
        })?;
        Ok(Undefined)
    }

    fn shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "curve")?,
            "visible",
            u.set(u.get(this, "tip")?, "visible", u.get(this, "visible")?)?,
        )?;
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn decimals(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(u.send(value, "toFixed", &[Number(2.0)])?, Kind::String))
    }

    fn tenths(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(u.send(value, "toFixed", &[Number(1.0)])?, Kind::String))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SPEED", Number(40.0))?;
        u.set(this, "MOST", Number(4.0))?;
        u.set(this, "HEIGHT", Number(36.0))?;
        u.set(this, "PAD", Number(5.0))?;
        u.set(this, "TICK", Number(3.0))?;
        u.set(this, "INK", Number(10264221.0))?;
        u.set(this, "ACCENT", Number(14131514.0))?;
        u.set(this, "GREYED", Number(0.45))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);

        let mut slider: Value;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "rate",
            u.construct(
                u.class("SrpMouseSlider")?,
                &[
                    content,
                    u.text("srp_mouse_accel"),
                    Number(0.01),
                    u.get(u.class("SrpAccel")?, "decimals")?,
                ],
            )?,
        )?;
        u.set(
            this,
            "start",
            u.construct(
                u.class("SrpMouseSlider")?,
                &[
                    content,
                    u.text("srp_mouse_accel_start"),
                    Number(0.5),
                    u.get(u.class("SrpAccel")?, "tenths")?,
                ],
            )?,
        )?;
        u.set(
            u.path(this, &["start", "slider"])?,
            "typedStep",
            Number(0.1),
        )?;
        u.set(
            this,
            "limit",
            u.construct(
                u.class("SrpMouseSlider")?,
                &[
                    content,
                    u.text("srp_mouse_accel_limit"),
                    Number(0.05),
                    u.get(u.class("SrpMouseSlider")?, "times")?,
                ],
            )?,
        )?;
        u.set(
            this,
            "sliders",
            u.list(&[
                u.get(this, "rate")?,
                u.get(this, "start")?,
                u.get(this, "limit")?,
            ]),
        )?;
        u.set(this, "curve", u.construct(u.class("Shape")?, &[])?)?;
        u.send(content, "addChild", &[u.get(this, "curve")?])?;
        let value = u.path(this, &["limit", "slider", "textFieldValue"])?;
        u.set(this, "flat", u.construct(u.class("TextField")?, &[])?)?;
        u.set(
            u.get(this, "flat")?,
            "embedFonts",
            u.get(value, "embedFonts")?,
        )?;
        u.set(
            u.get(this, "flat")?,
            "defaultTextFormat",
            u.send(value, "getTextFormat", &[])?,
        )?;
        u.set(
            u.get(this, "flat")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(u.get(this, "flat")?, "selectable", Flag(false))?;
        u.set(u.get(this, "flat")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "flat")?, "alpha", Number(0.8))?;
        u.send(content, "addChild", &[u.get(this, "flat")?])?;
        u.set(
            this,
            "tip",
            u.construct(u.class("scaleform.clik.controls.ToolTip")?, &[])?,
        )?;
        u.set(u.get(this, "tip")?, "name", u.text("_srp_mouse_accel_tip"))?;
        u.send(content, "addChild", &[u.get(this, "tip")?])?;
        {
            let iteration_values = u.get(this, "controls")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slider = u.at(iteration_values, key_of)?;
                u.send(
                    slider,
                    "addEventListener",
                    &[u.text("clikIndexChange"), u.get(this, "changed")?],
                )?;
            }
        }
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }
}

pub mod srp_borderless {
    use super::*;
    pub const SRP_BORDERLESS: Panel = Panel {
        name: "SrpBorderless",
        base: "Object",
        interfaces: &[],
        shared: &[Field("NAME", Kind::String), Field("GAP", Kind::Number)],
        instance: &[
            Field("box", Kind::Reference),
            Field("saved", Kind::String),
            Field("running", Kind::String),
            Field("fullscreen", Kind::Reference),
            Method("listen", listen),
            Method("answer", answer),
            Read("ready", get_ready),
            Read("pending", get_pending),
            Read("restart", get_restart),
            Method("save", save),
            Method("revert", revert),
            Method("layout", layout),
            Method("onFullscreen", on_fullscreen),
            Method("state", state),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn listen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let handler = Value::arg(args, 0);
        u.send(
            u.get(this, "box")?,
            "addEventListener",
            &[u.get(u.class("Event")?, "SELECT")?, handler],
        )?;
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if ((u.compare(u.get(values, "length")?, Number(4.0), Comparison::Less))
            || ((!u.equals(u.at(values, Number(2.0))?, u.text("1")))
                && (!u.equals(u.at(values, Number(2.0))?, u.text("0")))))
            || ((!u.equals(u.at(values, Number(3.0))?, u.text("1")))
                && (!u.equals(u.at(values, Number(3.0))?, u.text("0"))))
        {
            return Ok(Undefined);
        }
        u.set(u.get(this, "box")?, "label", u.at(values, Number(1.0))?)?;
        u.set(this, "saved", u.at(values, Number(2.0))?)?;
        u.set(this, "running", u.at(values, Number(3.0))?)?;
        u.set(
            u.get(this, "box")?,
            "selected",
            Flag(u.equals(u.get(this, "saved")?, u.text("1"))),
        )?;
        Ok(Undefined)
    }

    fn get_ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.equals(u.get(this, "saved")?, u.text(""))))
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.equals(u.get(this, "saved")?, u.text("")));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.send(this, "state", &[])?, u.get(this, "saved")?))
            }
        })))
    }

    fn get_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(
            !u.equals(u.get(this, "saved")?, u.get(this, "running")?),
        ))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "pending")?) {
            u.set(this, "saved", u.send(this, "state", &[])?)?;
            u.send(
                u.class("SrpExe")?,
                "call",
                &[
                    u.get(u.class("SrpBorderless")?, "NAME")?,
                    u.get(this, "saved")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.get(this, "saved")?, u.text("")) {
            u.set(
                u.get(this, "box")?,
                "selected",
                Flag(u.equals(u.get(this, "saved")?, u.text("1"))),
            )?;
        }
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let fullscreen_box = Value::arg(args, 0);
        let column = Number(u.number(Value::arg(args, 1)));

        if !u.equals(u.get(this, "fullscreen")?, fullscreen_box) {
            if !u.get(this, "fullscreen")?.missing() {
                u.send(
                    u.get(this, "fullscreen")?,
                    "removeEventListener",
                    &[
                        u.get(u.class("Event")?, "SELECT")?,
                        u.get(this, "onFullscreen")?,
                    ],
                )?;
            }
            u.set(this, "fullscreen", fullscreen_box)?;
            if !u.get(this, "fullscreen")?.missing() {
                u.send(
                    u.get(this, "fullscreen")?,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "SELECT")?,
                        u.get(this, "onFullscreen")?,
                    ],
                )?;
            }
        }
        if u.get(this, "fullscreen")?.missing() {
            return Ok(Undefined);
        }
        let mut label = Number(u.number(u.path(this, &["fullscreen", "x"])?));
        if !u.path(this, &["fullscreen", "textField"])?.missing() {
            label = Number(u.number(u.plus(
                label,
                Number(
                    (u.number(u.plus(
                        u.path(this, &["fullscreen", "textField", "x"])?,
                        u.path(this, &["fullscreen", "textField", "textWidth"])?,
                    ))) * (u.number(u.path(this, &["fullscreen", "scaleX"])?)),
                ),
            )));
        }
        u.set(
            u.get(this, "box")?,
            "x",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    column,
                    u.plus(label, u.get(u.class("SrpBorderless")?, "GAP")?),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "box")?,
            "y",
            u.path(this, &["fullscreen", "y"])?,
        )?;
        u.send(this, "onFullscreen", &[Null])?;
        Ok(Undefined)
    }

    fn on_fullscreen(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "box")?, "enabled", {
            let test = Flag(!u.get(this, "fullscreen")?.missing());
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["fullscreen", "selected"])?
            }
        })?;
        Ok(Undefined)
    }

    fn state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.truth(u.path(this, &["box", "selected"])?) {
                u.text("1")
            } else {
                u.text("0")
            },
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srp_borderless"))?;
        u.set(this, "GAP", Number(16.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.set(this, "saved", u.text(""))?;
        u.set(this, "running", u.text(""))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "box", u.construct(u.class("CheckBoxSkinned")?, &[])?)?;
        u.set(
            u.get(this, "box")?,
            "name",
            u.plus(u.text("_"), u.get(u.class("SrpBorderless")?, "NAME")?),
        )?;
        u.set(u.get(this, "box")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "box")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "box")?, "focusable", Flag(true))?;
        u.set(u.get(this, "box")?, "selected", Flag(false))?;
        u.set(u.get(this, "box")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "box")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "box")?])?;
        Ok(Undefined)
    }
}

pub mod srp_check_group {
    use super::*;
    pub const SRP_CHECK_GROUP: Panel = Panel {
        name: "SrpCheckGroup",
        base: "Object",
        interfaces: &[],
        shared: &[Field("GAMEPLAY_FRAME", Kind::Int)],
        instance: &[
            Field("heading", Kind::Reference),
            Field("options", Kind::Reference),
            Field("content", Kind::Reference),
            Method("option", option),
            Method("place", place),
            Method("answer", answer),
            Method("title", title),
            Method("layout", layout),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn option(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let mut each: Value;
        {
            let iteration_values = u.get(this, "options")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                each = u.at(iteration_values, key_of)?;
                if u.equals(u.get(each, "name")?, name) {
                    return Ok(each);
                }
            }
        }
        Ok(Null)
    }

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut each: Value;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "heading")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        {
            let iteration_values = u.get(this, "options")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                each = u.at(iteration_values, key_of)?;
                u.send(each, "place", &[])?;
            }
        }
        u.send(this, "show", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpCheckGroup")?, "GAMEPLAY_FRAME")?,
        ) {
            match (|| -> Reply<Option<Value>> {
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("srp_hud_texts")],
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        let each = if u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater) {
            u.send(this, "option", &[u.at(values, Number(0.0))?])?
        } else {
            Null
        };
        if !each.missing() {
            u.send(
                each,
                "answer",
                &[u.send(values, "slice", &[Number(1.0), Number(3.0)])?],
            )?;
        }
        Ok(Undefined)
    }

    fn title(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "heading")?, "text", text)?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let style = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        u.send(
            u.class("SrpLanguage")?,
            "restyle",
            &[u.get(this, "heading")?, style],
        )?;
        u.set(u.get(this, "heading")?, "x", x)?;
        u.set(u.get(this, "heading")?, "y", y)?;
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "heading")?, "visible", {
            let test = Flag(u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(u.class("SrpCheckGroup")?, "GAMEPLAY_FRAME")?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.path(this, &["heading", "text"])?, u.text("")))
            }
        })?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GAMEPLAY_FRAME", Number(1.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        let style = Value::arg(args, 1);
        let names = Value::arg(args, 2);

        let mut name: Value;
        u.set(this, "options", u.list(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(this, "heading", u.construct(u.class("TextField")?, &[])?)?;
        u.set(
            u.get(this, "heading")?,
            "embedFonts",
            u.get(style, "embedFonts")?,
        )?;
        u.set(u.get(this, "heading")?, "selectable", Flag(false))?;
        u.set(u.get(this, "heading")?, "mouseEnabled", Flag(false))?;
        let format = u.get(style, "defaultTextFormat")?;
        u.set(u.get(this, "heading")?, "defaultTextFormat", format)?;
        u.set(u.get(this, "heading")?, "filters", u.get(style, "filters")?)?;
        u.set(u.get(this, "heading")?, "width", u.get(style, "width")?)?;
        u.set(u.get(this, "heading")?, "height", u.get(style, "height")?)?;
        u.set(u.get(this, "heading")?, "name", u.text("_srp_check_group"))?;
        u.set(u.get(this, "heading")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "heading")?])?;
        {
            let iteration_values = names;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(
                    u.get(this, "options")?,
                    "push",
                    &[u.construct(
                        u.class("SrpCheckOption")?,
                        &[content, name, Number(0.0), Number(0.0)],
                    )?],
                )?;
            }
        }
        Ok(Undefined)
    }
}

pub mod srp_check_option {
    use super::*;
    pub const SRP_CHECK_OPTION: Panel = Panel {
        name: "SrpCheckOption",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("GAMEPLAY_FRAME", Kind::Int),
            Field("CONTROLS_FRAME", Kind::Int),
            Method("state", state),
        ],
        instance: &[
            Field("box", Kind::Reference),
            Field("name", Kind::String),
            Field("content", Kind::Reference),
            Field("frame", Kind::Int),
            Field("saved", Kind::String),
            Method("place", place),
            Method("answer", answer),
            Read("pending", get_pending),
            Method("save", save),
            Method("revert", revert),
            Read("ready", get_ready),
            Read("savedOn", get_saved_on),
            Method("show", show),
            Method("ask", ask),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "box")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "show", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(this, "frame")?,
        ) {
            u.send(this, "ask", &[Null])?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if (u.compare(u.get(values, "length")?, Number(2.0), Comparison::Less))
            || ((!u.equals(u.at(values, Number(1.0))?, u.text("1")))
                && (!u.equals(u.at(values, Number(1.0))?, u.text("0"))))
        {
            return Ok(Undefined);
        }
        u.set(u.get(this, "box")?, "label", u.at(values, Number(0.0))?)?;
        u.set(this, "saved", u.at(values, Number(1.0))?)?;
        u.send(this, "revert", &[])?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.equals(u.get(this, "saved")?, u.text("")));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.send(
                        u.class("SrpCheckOption")?,
                        "state",
                        &[u.path(this, &["box", "selected"])?],
                    )?,
                    u.get(this, "saved")?,
                ))
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "saved",
            u.send(
                u.class("SrpCheckOption")?,
                "state",
                &[u.path(this, &["box", "selected"])?],
            )?,
        )?;
        u.send(this, "ask", &[u.get(this, "saved")?])?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "box")?,
            "selected",
            Flag(u.equals(u.get(this, "saved")?, u.text("1"))),
        )?;
        Ok(Undefined)
    }

    fn get_ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.equals(u.get(this, "saved")?, u.text(""))))
    }

    fn get_saved_on(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.equals(u.get(this, "saved")?, u.text("1"))))
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "box")?, "visible", {
            let test = Flag(u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(this, "frame")?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "saved")?, u.text("")))
            }
        })?;
        Ok(Undefined)
    }

    fn state(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let selected = Flag(u.truth(Value::arg(args, 0)));
        Ok(u.coerce(
            if u.truth(selected) {
                u.text("1")
            } else {
                u.text("0")
            },
            Kind::String,
        ))
    }

    fn ask(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(u.class("SrpExe")?, "call", &[u.get(this, "name")?, state])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GAMEPLAY_FRAME", Number(1.0))?;
        u.set(this, "CONTROLS_FRAME", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(u.number(Value::arg(args, 2)));
        let y = Number(u.number(Value::arg(args, 3)));
        let frame =
            Number(f64::from(u.int(args.get(4).copied().unwrap_or(
                u.get(u.class("SrpCheckOption")?, "GAMEPLAY_FRAME")?,
            ))));
        u.set(this, "saved", u.text(""))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(this, "name", name)?;
        u.set(this, "frame", frame)?;
        u.set(this, "box", u.construct(u.class("CheckBoxSkinned")?, &[])?)?;
        u.set(u.get(this, "box")?, "name", u.plus(u.text("_"), name))?;
        u.set(u.get(this, "box")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "box")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "box")?, "focusable", Flag(true))?;
        u.set(u.get(this, "box")?, "selected", Flag(false))?;
        u.set(u.get(this, "box")?, "x", x)?;
        u.set(u.get(this, "box")?, "y", y)?;
        u.set(u.get(this, "box")?, "alpha", Number(1.0))?;
        u.send(content, "addChild", &[u.get(this, "box")?])?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }
}

pub mod srp_crosshair_choice {
    use super::*;
    pub const SRP_CROSSHAIR_CHOICE: Panel = Panel {
        name: "SrpCrosshairChoice",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("GAMEPLAY_FRAME", Kind::Int),
            Field("DYNAMIC", Kind::Int),
            Field("STATIC", Kind::Int),
            Field("HIDDEN", Kind::Int),
            Field("MENU_WIDTH", Kind::Number),
            Method("ask", ask),
        ],
        instance: &[
            Field("menu", Kind::Reference),
            Field("content", Kind::Reference),
            Field("stock", Kind::Reference),
            Field("saved", Kind::String),
            Method("texts", texts),
            Method("place", place),
            Method("answer", answer),
            Method("pick", pick),
            Read("pending", get_pending),
            Method("save", save),
            Method("revert", revert),
            Method("stockChoice", stock_choice),
            Method("onStock", on_stock),
            Method("state", state),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dynamic_text = u.coerce(Value::arg(args, 0), Kind::String);
        let static_text = u.coerce(Value::arg(args, 1), Kind::String);
        let hidden_text = u.coerce(Value::arg(args, 2), Kind::String);
        u.set(
            u.get(this, "menu")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.list(&[dynamic_text, static_text, hidden_text])],
            )?,
        )?;
        u.set(u.get(this, "menu")?, "menuRowCount", Number(3.0))?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let box_ = u.cast(
            u.send(
                u.get(this, "content")?,
                "getChildByName",
                &[u.text("_setter_static_cross")],
            )?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if !u.equals(box_, u.get(this, "stock")?) {
            if !u.get(this, "stock")?.missing() {
                u.send(
                    u.get(this, "stock")?,
                    "removeEventListener",
                    &[u.get(u.class("Event")?, "SELECT")?, u.get(this, "onStock")?],
                )?;
            }
            u.set(this, "stock", box_)?;
            if !u.get(this, "stock")?.missing() {
                u.send(
                    u.get(this, "stock")?,
                    "addEventListener",
                    &[u.get(u.class("Event")?, "SELECT")?, u.get(this, "onStock")?],
                )?;
                u.set(u.get(this, "stock")?, "visible", Flag(false))?;
            }
        }
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "menu")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "show", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpCrosshairChoice")?, "GAMEPLAY_FRAME")?,
        ) {
            u.send(u.class("SrpCrosshairChoice")?, "ask", &[Null])?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if (u.compare(u.get(values, "length")?, Number(2.0), Comparison::Less))
            || ((!u.equals(u.at(values, Number(1.0))?, u.text("1")))
                && (!u.equals(u.at(values, Number(1.0))?, u.text("0"))))
        {
            return Ok(Undefined);
        }
        u.set(this, "saved", u.at(values, Number(1.0))?)?;
        u.send(this, "revert", &[])?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn pick(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((!u.get(this, "stock")?.missing())
            && (!u.equals(
                u.path(this, &["menu", "selectedIndex"])?,
                u.get(u.class("SrpCrosshairChoice")?, "HIDDEN")?,
            )))
            && (u.compare(
                u.path(this, &["menu", "selectedIndex"])?,
                Number(0.0),
                Comparison::GreaterEqual,
            ))
        {
            u.set(
                u.get(this, "stock")?,
                "selected",
                Flag(u.equals(
                    u.path(this, &["menu", "selectedIndex"])?,
                    u.get(u.class("SrpCrosshairChoice")?, "STATIC")?,
                )),
            )?;
        }
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.equals(u.get(this, "saved")?, u.text("")));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.send(this, "state", &[])?, u.get(this, "saved")?))
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(this, "saved", u.send(this, "state", &[])?)?;
        u.send(
            u.class("SrpCrosshairChoice")?,
            "ask",
            &[u.get(this, "saved")?],
        )?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "menu")?,
            "selectedIndex",
            if u.equals(u.get(this, "saved")?, u.text("1")) {
                u.get(u.class("SrpCrosshairChoice")?, "HIDDEN")?
            } else {
                u.send(this, "stockChoice", &[])?
            },
        )?;
        Ok(Undefined)
    }

    fn stock_choice(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            if (!u.get(this, "stock")?.missing())
                && (u.truth(u.path(this, &["stock", "selected"])?))
            {
                u.get(u.class("SrpCrosshairChoice")?, "STATIC")?
            } else {
                u.get(u.class("SrpCrosshairChoice")?, "DYNAMIC")?
            },
        ))))
    }

    fn on_stock(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(
            u.path(this, &["menu", "selectedIndex"])?,
            u.get(u.class("SrpCrosshairChoice")?, "HIDDEN")?,
        ) {
            u.set(
                u.get(this, "menu")?,
                "selectedIndex",
                u.send(this, "stockChoice", &[])?,
            )?;
        }
        Ok(Undefined)
    }

    fn state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.equals(
                u.path(this, &["menu", "selectedIndex"])?,
                u.get(u.class("SrpCrosshairChoice")?, "HIDDEN")?,
            ) {
                u.text("1")
            } else {
                u.text("0")
            },
            Kind::String,
        ))
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "menu")?, "visible", {
            let test = {
                let test = {
                    let test = Flag(u.equals(
                        u.path(this, &["content", "currentFrame"])?,
                        u.get(u.class("SrpCrosshairChoice")?, "GAMEPLAY_FRAME")?,
                    ));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(u.get(this, "saved")?, u.text("")))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.path(this, &["menu", "dataProvider"])?.missing())
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.path(this, &["menu", "dataProvider", "length"])?,
                    Number(3.0),
                ))
            }
        })?;
        Ok(Undefined)
    }

    fn ask(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);
        match (|| -> Reply<Option<Value>> {
            if state.missing() {
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.get(this, "NAME")?],
                )?;
            } else {
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.get(this, "NAME")?, state],
                )?;
            }
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srp_hide_crosshair"))?;
        u.set(this, "GAMEPLAY_FRAME", Number(1.0))?;
        u.set(this, "STATIC", Number(1.0))?;
        u.set(this, "HIDDEN", Number(2.0))?;
        u.set(this, "MENU_WIDTH", Number(184.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.set(this, "saved", u.text(""))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "menu",
            u.construct(u.class("DropdownMenuSkinned")?, &[])?,
        )?;
        u.set(u.get(this, "menu")?, "name", u.text("_srp_crosshair"))?;
        u.set(u.get(this, "menu")?, "autoSize", u.text("none"))?;
        u.set(
            u.get(this, "menu")?,
            "dropdown",
            u.text("OptionScrollingList"),
        )?;
        u.set(
            u.get(this, "menu")?,
            "itemRenderer",
            u.text("OptionsListRenderer"),
        )?;
        u.set(u.get(this, "menu")?, "menuDirection", u.text("down"))?;
        u.set(u.get(this, "menu")?, "menuMargin", Number(0.0))?;
        u.set(u.get(this, "menu")?, "menuRowsFixed", Flag(false))?;
        u.set(
            u.get(this, "menu")?,
            "menuWidth",
            u.get(u.class("SrpCrosshairChoice")?, "MENU_WIDTH")?,
        )?;
        u.set(u.get(this, "menu")?, "menuWrapping", u.text("normal"))?;
        u.set(u.get(this, "menu")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "menu")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "menu")?,
            "width",
            u.get(u.class("SrpCrosshairChoice")?, "MENU_WIDTH")?,
        )?;
        u.set(u.get(this, "menu")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "menu")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "menu")?])?;
        Ok(Undefined)
    }
}

pub mod srp_distance_detail {
    use super::*;
    pub const SRP_DISTANCE_DETAIL: Panel = Panel {
        name: "SrpDistanceDetail",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ROW_STEP", Kind::Number),
            Method("apply", apply),
            Method("finish", finish),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn apply(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let settings = Value::arg(args, 0);

        let content = u.get(settings, "settings_content")?;
        if content.missing() {
            return Ok(Undefined);
        }
        let mut picker = u.cast(
            u.at(content, u.text("_distance_detail"))?,
            u.class("OptionStepperCyclic")?,
        );
        if (picker.missing()) && (u.equals(u.get(content, "currentFrame")?, Number(3.0))) {
            picker = u.construct(u.class("OptionStepperCyclic")?, &[])?;
            u.set(picker, "name", u.text("_distance_detail"))?;
            u.set(picker, "enableInitCallback", Flag(false))?;
            u.put(content, u.text("_distance_detail"), picker)?;
            u.send(content, "addChild", &[picker])?;
        }
        if !picker.missing() {
            u.set(picker, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn finish(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let settings = Value::arg(args, 0);

        let mut row: Value;
        let content = u.get(settings, "settings_content")?;
        if (content.missing()) || (!u.equals(u.get(content, "currentFrame")?, Number(3.0))) {
            return Ok(Undefined);
        }
        let picker = u.cast(
            u.at(content, u.text("_distance_detail"))?,
            u.class("OptionStepperCyclic")?,
        );
        let previous = u.cast(
            u.at(content, u.text("_motion_blur"))?,
            u.class("DisplayObject")?,
        );
        if (picker.missing()) || (previous.missing()) {
            return Ok(Undefined);
        }
        let rows = u.list(&[
            u.text("_texture_q"),
            u.text("_geometry_q"),
            u.text("_lighting_q"),
            u.text("_shadow_q"),
            u.text("_water_q"),
            u.text("_decorations"),
            u.text("_post_process"),
            u.text("_ao_q"),
            u.text("_particples_q"),
            u.text("_motion_blur"),
        ]);
        let top = Number(u.number(u.get(u.at(content, u.text("_texture_q"))?, "y")?));
        let mut shown = Number(0.0);
        let mut i = Number(0.0);
        while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            row = u.at(content, u.at(rows, i)?)?;
            u.set(
                row,
                "visible",
                Flag(u.compare(
                    u.send(
                        u.get(u.class("SrpVideoTab")?, "UNREAD")?,
                        "indexOf",
                        &[u.at(rows, i)?],
                    )?,
                    Number(0.0),
                    Comparison::Less,
                )),
            )?;
            if u.truth(u.get(row, "visible")?) {
                u.set(
                    row,
                    "y",
                    u.plus(
                        top,
                        Number(
                            (u.number({
                                let prior = shown;
                                shown = Number(f64::from(u.int(Number((u.number(prior)) + 1.0))));
                                prior
                            })) * (u.number(u.get(this, "ROW_STEP")?)),
                        ),
                    ),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(picker, "x", u.get(previous, "x")?)?;
        u.set(
            picker,
            "y",
            u.plus(
                top,
                Number((u.number(shown)) * (u.number(u.get(this, "ROW_STEP")?))),
            ),
        )?;
        u.set(picker, "width", u.get(previous, "width")?)?;
        u.set(picker, "height", u.get(previous, "height")?)?;
        u.set(picker, "alpha", Number(1.0))?;
        u.set(picker, "visible", Flag(true))?;
        u.send(
            content,
            "setChildIndex",
            &[
                picker,
                Number((u.number(u.get(content, "numChildren")?)) - (1.0)),
            ],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ROW_STEP", Number(27.0))?;
        Ok(Undefined)
    }
}

pub mod srp_effect_choice {
    use super::*;
    pub const SRP_EFFECT_CHOICE: Panel = Panel {
        name: "SrpEffectChoice",
        base: "Sprite",
        interfaces: &[],
        shared: &[Method("indexIn", index_in), Method("fit", fit)],
        instance: &[
            Field("picker", Kind::Reference),
            Field("command", Kind::String),
            Field("hint", Kind::String),
            Field("focusRow", Kind::Reference),
            Field("changed", Kind::Reference),
            Field("labels", Kind::Reference),
            Field("saved", Kind::String),
            Field("running", Kind::String),
            Field("_need", Kind::String),
            Read("need", get_need),
            Write("need", set_need),
            Read("ready", get_ready),
            Read("pending", get_pending),
            Read("restart", get_restart),
            Method("answer", answer),
            Method("revert", revert),
            Method("cycle", cycle),
            Method("select", select),
            Method("focus", focus),
            Method("save", save),
        ],
        start: None,
        create: Some(build),
    };

    fn get_need(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_need")?, Kind::String))
    }

    fn set_need(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let line = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_need", line)?;
        u.set(u.get(this, "picker")?, "enabled", Flag(line.missing()))?;
        u.set(
            u.get(this, "picker")?,
            "alpha",
            if line.missing() {
                Number(1.0)
            } else {
                Number(0.5)
            },
        )?;
        Ok(Undefined)
    }

    fn get_ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "saved")?.missing()))
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.get(this, "ready")?;
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.string(u.path(this, &["picker", "selectedIndex"])?),
                    u.get(this, "saved")?,
                ))
            }
        })))
    }

    fn get_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.get(this, "ready")?;
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "saved")?, u.get(this, "running")?))
            }
        })))
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        let choices = Value::arg(args, 1);
        if ((u.compare(u.get(choices, "length")?, Number(2.0), Comparison::Less))
            || (u.compare(u.get(values, "length")?, Number(3.0), Comparison::Less)))
            || (!(u.truth(u.at(values, Number(1.0))?)))
        {
            u.set(this, "saved", u.set(this, "running", Null)?)?;
            u.set(this, "visible", Flag(false))?;
            return Ok(Undefined);
        }
        if (!(u.truth(u.send(
            u.class("SrpEffectChoice")?,
            "indexIn",
            &[u.at(values, Number(2.0))?, choices],
        )?)))
            || ((u.compare(u.get(values, "length")?, Number(3.0), Comparison::Greater))
                && (!(u.truth(u.send(
                    u.class("SrpEffectChoice")?,
                    "indexIn",
                    &[u.at(values, Number(3.0))?, choices],
                )?))))
        {
            return Ok(Undefined);
        }
        u.set(this, "labels", choices)?;
        u.set(this, "saved", u.at(values, Number(2.0))?)?;
        if u.compare(u.get(values, "length")?, Number(3.0), Comparison::Greater) {
            u.set(this, "running", u.at(values, Number(3.0))?)?;
        } else if (u.get(this, "running")?.missing())
            || (u.equals(u.get(this, "command")?, u.text("srp_sun_contact")))
        {
            u.set(this, "running", u.get(this, "saved")?)?;
        }
        u.set(u.get(this, "picker")?, "label", u.at(values, Number(1.0))?)?;
        u.set(
            u.get(this, "picker")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(this, "labels")?],
            )?,
        )?;
        u.send(this, "revert", &[])?;
        Ok(Undefined)
    }

    fn index_in(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let choices = Value::arg(args, 1);
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.equals(u.string(Number(f64::from(u.int(value)))), value));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        Number(f64::from(u.int(value))),
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    Number(f64::from(u.int(value))),
                    u.get(choices, "length")?,
                    Comparison::Less,
                ))
            }
        })))
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "ready")?)) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "picker")?,
            "removeEventListener",
            &[u.text("clikIndexChange"), u.get(this, "select")?],
        )?;
        u.set(
            u.get(this, "picker")?,
            "selectedIndex",
            Number(f64::from(u.int(u.get(this, "saved")?))),
        )?;
        u.send(u.get(this, "picker")?, "invalidateSelectedIndex", &[])?;
        u.send(u.get(this, "picker")?, "validateNow", &[])?;
        u.send(
            u.class("SrpEffectChoice")?,
            "fit",
            &[u.path(this, &["picker", "textField"])?, Number(160.0)],
        )?;
        u.send(
            u.class("SrpEffectChoice")?,
            "fit",
            &[u.path(this, &["picker", "textField2"])?, Number(88.0)],
        )?;
        u.send(
            u.get(this, "picker")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "select")?],
        )?;
        Ok(Undefined)
    }

    fn fit(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let width = Number(u.number(Value::arg(args, 1)));

        let format = u.get(field, "defaultTextFormat")?;
        u.set(field, "width", width)?;
        u.set(field, "multiline", Flag(true))?;
        u.set(field, "wordWrap", Flag(true))?;
        let mut size = Number(f64::from(u.int(Number(15.0))));
        while u.compare(size, Number(12.0), Comparison::GreaterEqual) {
            u.iteration()?;
            u.set(format, "size", size)?;
            u.set(field, "defaultTextFormat", format)?;
            u.send(field, "setTextFormat", &[format])?;
            if (u.compare(
                u.get(field, "textHeight")?,
                Number(35.0),
                Comparison::LessEqual,
            )) && (u.compare(
                u.plus(u.get(field, "textWidth")?, Number(3.0)),
                width,
                Comparison::LessEqual,
            )) {
                break;
            }
            size = Number(f64::from(u.int(Number((u.number(size)) - 1.0))));
        }
        u.set(
            field,
            "height",
            u.plus(
                u.send(u.class("Math")?, "ceil", &[u.get(field, "textHeight")?])?,
                Number(4.0),
            ),
        )?;
        u.set(
            field,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (12.0) - ((u.number(u.get(field, "height")?)) / (2.0)),
                )],
            )?,
        )?;
        Ok(Undefined)
    }

    fn cycle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((!(u.truth(u.get(this, "ready")?))) || (!(u.truth(u.get(this, "visible")?))))
            || (!u.get(this, "need")?.missing())
        {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "picker")?,
            "selectedIndex",
            Number(
                (u.number(u.plus(u.path(this, &["picker", "selectedIndex"])?, Number(1.0))))
                    % (u.number(u.path(this, &["labels", "length"])?)),
            ),
        )?;
        u.send(u.get(this, "picker")?, "validateNow", &[])?;
        u.send(
            u.class("SrpEffectChoice")?,
            "fit",
            &[u.path(this, &["picker", "textField2"])?, Number(88.0)],
        )?;
        Ok(Undefined)
    }

    fn select(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(this, "focus", &[event])?;
        if !u.get(this, "changed")?.missing() {
            u.send(this, "changed", &[event])?;
        }
        Ok(Undefined)
    }

    fn focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "ready")?)) && (u.truth(u.get(this, "visible")?)) {
            u.send(this, "focusRow", &[this])?;
        }
        Ok(Undefined)
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "saved",
            u.string(u.path(this, &["picker", "selectedIndex"])?),
        )?;
        u.send(
            u.class("SrpExe")?,
            "call",
            &[u.get(this, "command")?, u.get(this, "saved")?],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let command = u.coerce(Value::arg(args, 0), Kind::String);

        u.set(this, "labels", u.list(&[]))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "command", command)?;
        u.set(this, "name", u.plus(command, u.text("_row")))?;
        u.set(
            this,
            "picker",
            u.construct(u.class("OptionStepperCyclic")?, &[])?,
        )?;
        u.set(u.get(this, "picker")?, "name", u.plus(u.text("_"), command))?;
        u.set(u.get(this, "picker")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "picker")?, "tipEnabled", Flag(false))?;
        u.set(u.get(this, "picker")?, "focusable", Flag(true))?;
        u.set(u.get(this, "picker")?, "alpha", Number(1.0))?;
        u.send(this, "addChild", &[u.get(this, "picker")?])?;
        let quick = u.construct(u.class("Sprite")?, &[])?;
        u.set(quick, "name", u.plus(command, u.text("_quick")))?;
        u.send(
            u.get(quick, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(0.001)],
        )?;
        u.send(
            u.get(quick, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(-8.0), Number(162.0), Number(39.0)],
        )?;
        u.send(
            u.get(quick, "graphics")?,
            "drawRect",
            &[Number(184.0), Number(-8.0), Number(78.0), Number(39.0)],
        )?;
        u.send(u.get(quick, "graphics")?, "endFill", &[])?;
        u.send(
            quick,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "cycle")?,
            ],
        )?;
        u.send(this, "addChild", &[quick])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "focus")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "focus")?,
            ],
        )?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod srp_exe {
    use super::*;
    pub const SRP_EXE: Panel = Panel {
        name: "SrpExe",
        base: "Object",
        interfaces: &[],
        shared: &[Field("standIn", Kind::Reference), Method("call", call)],
        instance: &[],
        start: None,
        create: None,
    };

    fn call(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        if !u.get(this, "standIn")?.missing() {
            u.send(this, "standIn", &[name, value])?;
            return Ok(Undefined);
        }
        match (|| -> Reply<Option<Value>> {
            if value.missing() {
                u.send(u.class("ExternalInterface")?, "call", &[name])?;
            } else {
                u.send(u.class("ExternalInterface")?, "call", &[name, value])?;
            }
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }
}

pub mod srp_extra_effects {
    use super::*;
    pub const SRP_EXTRA_EFFECTS: Panel = Panel {
        name: "SrpExtraEffects",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("TONE", Kind::String),
            Field("HDR", Kind::String),
            Field("NAMES", Kind::Reference),
            Field("LABEL", Kind::Uint),
            Field("BODY", Kind::Uint),
            Field("PLUS", Kind::Uint),
            Field("MINUS", Kind::Uint),
            Method("named", named),
            Method("line", line),
        ],
        instance: &[
            Field("content", Kind::Reference),
            Field("button", Kind::Reference),
            Field("panel", Kind::Reference),
            Field("ink", Kind::Reference),
            Field("mark", Kind::Reference),
            Field("rows", Kind::Reference),
            Field("navigation", Kind::Reference),
            Field("choices", Kind::Reference),
            Field("hidden", Kind::Reference),
            Field("current", Kind::Reference),
            Field("heading", Kind::Reference),
            Field("title", Kind::Reference),
            Field("detail", Kind::Reference),
            Field("benefit", Kind::Reference),
            Field("cost", Kind::Reference),
            Field("plus", Kind::Reference),
            Field("minus", Kind::Reference),
            Field("requirement", Kind::Reference),
            Field("timing", Kind::Reference),
            Field("notices", Kind::Reference),
            Field("restore", Kind::Reference),
            Method("field", field),
            Method("listen", listen),
            Method("place", place),
            Method("texts", texts),
            Method("answer", answer),
            Method("need", need),
            Read("pending", get_pending),
            Read("restart", get_restart),
            Method("save", save),
            Method("revert", revert),
            Method("toggle", toggle),
            Method("close", close),
            Method("cover", cover),
            Method("layout", layout),
            Method("roomForButton", room_for_button),
            Method("refresh", refresh),
            Method("explain", explain),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        let color = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let size = Number(f64::from(u.int(Value::arg(args, 2))));

        let format = u.send(
            u.class("SrpLanguage")?,
            "noteFormat",
            &[u.get(this, "content")?],
        )?;
        u.set(format, "color", color)?;
        u.set(format, "size", size)?;
        u.set(format, "leading", Number(2.0))?;
        let text = u.send(
            u.class("SrpLanguage")?,
            "text",
            &[format, Number(280.0), Number(30.0)],
        )?;
        u.set(text, "name", u.plus(u.text("_srp_effect_"), key))?;
        u.set(text, "multiline", Flag(true))?;
        u.set(text, "wordWrap", Flag(true))?;
        u.send(u.get(this, "panel")?, "addChild", &[text])?;
        Ok(text)
    }

    fn named(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.compare(
            u.send(u.get(this, "NAMES")?, "indexOf", &[name])?,
            Number(0.0),
            Comparison::GreaterEqual,
        )))
    }

    fn listen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let handler = Value::arg(args, 0);
        let mut row: Value;
        {
            let iteration_values = u.get(this, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.set(row, "changed", handler)?;
            }
        }
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "close", &[])?;
        u.set(
            u.get(this, "panel")?,
            "visible",
            u.set(u.get(this, "button")?, "visible", Flag(false))?,
        )?;
        u.set(this, "navigation", u.list(&[]))?;
        u.set(this, "current", Null)?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "panel")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "button")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        Ok(Undefined)
    }

    fn texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        let mut row: Value;
        if u.compare(
            u.get(values, "length")?,
            u.plus(
                Number(
                    (2.0) * (u.number(u.path(u.class("SrpExtraEffects")?, &["NAMES", "length"])?)),
                ),
                Number(4.0),
            ),
            Comparison::Less,
        ) {
            return Ok(Undefined);
        }
        let ask = Flag(u.equals(u.path(this, &["navigation", "length"])?, Number(0.0)));
        u.set(
            this,
            "navigation",
            u.send(
                values,
                "slice",
                &[
                    u.path(u.class("SrpExtraEffects")?, &["NAMES", "length"])?,
                    u.plus(
                        u.path(u.class("SrpExtraEffects")?, &["NAMES", "length"])?,
                        Number(2.0),
                    ),
                ],
            )?,
        )?;
        u.set(
            this,
            "choices",
            u.send(
                values,
                "slice",
                &[
                    u.plus(
                        u.path(u.class("SrpExtraEffects")?, &["NAMES", "length"])?,
                        Number(2.0),
                    ),
                    u.plus(
                        u.path(u.class("SrpExtraEffects")?, &["NAMES", "length"])?,
                        Number(4.0),
                    ),
                ],
            )?,
        )?;
        u.set(
            this,
            "notices",
            u.send(
                values,
                "slice",
                &[
                    u.plus(
                        u.path(u.class("SrpExtraEffects")?, &["NAMES", "length"])?,
                        Number(4.0),
                    ),
                    u.plus(
                        Number(
                            (2.0)
                                * (u.number(
                                    u.path(u.class("SrpExtraEffects")?, &["NAMES", "length"])?,
                                )),
                        ),
                        Number(4.0),
                    ),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "heading")?,
            "text",
            u.at(u.get(this, "navigation")?, Number(0.0))?,
        )?;
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["rows", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.set(u.at(u.get(this, "rows")?, i)?, "hint", u.at(values, i)?)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if u.truth(ask) {
            {
                let iteration_values = u.get(this, "rows")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    u.send(u.class("SrpExe")?, "call", &[u.get(row, "command")?, Null])?;
                }
            }
        }
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        let name = u.coerce(u.at(values, Number(0.0))?, Kind::String);
        let row = u.at(
            u.get(this, "rows")?,
            u.send(
                u.get(u.class("SrpExtraEffects")?, "NAMES")?,
                "indexOf",
                &[name],
            )?,
        )?;
        if (u.equals(name, u.get(u.class("SrpExtraEffects")?, "TONE")?))
            || (u.equals(name, u.get(u.class("SrpExtraEffects")?, "HDR")?))
        {
            u.send(
                row,
                "answer",
                &[values, u.send(values, "slice", &[Number(4.0)])?],
            )?;
        } else {
            u.send(row, "answer", &[values, u.get(this, "choices")?])?;
        }
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn need(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let command = u.coerce(Value::arg(args, 0), Kind::String);
        let line = u.coerce(Value::arg(args, 1), Kind::String);

        let row = u.at(
            u.get(this, "rows")?,
            u.send(
                u.get(u.class("SrpExtraEffects")?, "NAMES")?,
                "indexOf",
                &[command],
            )?,
        )?;
        if u.equals(u.get(row, "need")?, line) {
            return Ok(Undefined);
        }
        u.set(row, "need", line)?;
        if u.truth(u.path(this, &["panel", "visible"])?) {
            u.send(this, "explain", &[u.get(this, "current")?])?;
        }
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        {
            let iteration_values = u.get(this, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if u.truth(u.get(row, "pending")?) {
                    return Ok(Flag(true));
                }
            }
        }
        Ok(Flag(false))
    }

    fn get_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        {
            let iteration_values = u.get(this, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if u.truth(u.get(row, "restart")?) {
                    return Ok(Flag(true));
                }
            }
        }
        Ok(Flag(false))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        {
            let iteration_values = u.get(this, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.send(row, "save", &[])?;
            }
        }
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        {
            let iteration_values = u.get(this, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.send(row, "revert", &[])?;
            }
        }
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn toggle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.send(this, "close", &[])?))
            || (!(u.truth(u.path(this, &["button", "visible"])?)))
        {
            return Ok(Undefined);
        }
        u.set(this, "hidden", u.list(&[]))?;
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item: Value;
        if u.get(this, "hidden")?.missing() {
            return Ok(Flag(false));
        }
        if u.equals(u.path(this, &["content", "currentFrame"])?, Number(3.0)) {
            {
                let iteration_values = u.get(this, "hidden")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    item = u.at(iteration_values, key_of)?;
                    if u.equals(u.get(item, "parent")?, u.get(this, "content")?) {
                        u.set(item, "visible", Flag(true))?;
                    }
                }
            }
        }
        u.set(this, "hidden", Null)?;
        u.set(u.get(this, "panel")?, "visible", Flag(false))?;
        if u.truth(u.path(this, &["navigation", "length"])?) {
            u.set(
                u.get(this, "button")?,
                "label",
                u.at(u.get(this, "navigation")?, Number(0.0))?,
            )?;
        }
        if u.equals(u.path(this, &["content", "currentFrame"])?, Number(3.0)) {
            u.send(this, "restore", &[])?;
        }
        Ok(Flag(true))
    }

    fn cover(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut child: Value;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["content", "numChildren"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            child = u.send(u.get(this, "content")?, "getChildAt", &[i])?;
            if ((u.equals(child, u.get(this, "button")?))
                || (u.equals(child, u.get(this, "panel")?)))
                || (!(u.truth(u.get(child, "visible")?)))
            {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if u.compare(
                u.send(u.get(this, "hidden")?, "indexOf", &[child])?,
                Number(0.0),
                Comparison::Less,
            ) {
                u.send(u.get(this, "hidden")?, "push", &[child])?;
            }
            u.set(child, "visible", Flag(false))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.path(this, &["content", "currentFrame"])?, Number(3.0)) {
            return Ok(Undefined);
        }
        let left = u.at(u.get(this, "content")?, u.text("_select_monitor"))?;
        let right = u.at(u.get(this, "content")?, u.text("_overall_graphics"))?;
        let preset = u.at(u.get(this, "content")?, u.text("button_default_video"))?;
        if ((!(u.truth(left))) || (!(u.truth(right)))) || (!(u.truth(preset))) {
            return Ok(Undefined);
        }
        u.set(u.get(this, "panel")?, "x", u.get(left, "x")?)?;
        u.set(u.get(this, "button")?, "x", u.get(right, "x")?)?;
        u.set(u.get(this, "button")?, "y", u.get(preset, "y")?)?;
        u.set(u.get(this, "button")?, "width", u.get(right, "width")?)?;
        u.set(u.get(this, "button")?, "height", u.get(preset, "height")?)?;
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn room_for_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut control: Value;
        let top = u.at(u.get(this, "content")?, u.text("_lighting_q"))?;
        if (!(u.truth(top))) || (!(u.truth(u.path(this, &["button", "y"])?))) {
            return Ok(Undefined);
        }
        let step = Number(u.number(u.get(top, "height")?));
        let order = u.list(&[
            u.text("_lighting_q"),
            u.text("_shadow_q"),
            u.text("_water_q"),
            u.text("_post_process"),
            u.text("_ao_q"),
            u.text("_particples_q"),
            u.text("_motion_blur"),
            u.text("_distance_detail"),
            u.text("_srp_occlusion"),
            u.text("_srp_render_scale"),
            u.text("_srp_perf_readout"),
            u.text("_srp_dxvk_low_latency"),
        ]);
        let start = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                ((u.number(u.path(this, &["button", "y"])?)) - (5.0))
                    - ((u.number(u.get(order, "length")?)) * (u.number(step))),
            )],
        )?));
        let mut i = Number(0.0);
        while u.compare(i, u.get(order, "length")?, Comparison::Less) {
            u.iteration()?;
            control = u.send(
                u.get(this, "content")?,
                "getChildByName",
                &[u.at(order, i)?],
            )?;
            if u.truth(control) {
                u.set(
                    control,
                    "y",
                    u.plus(start, Number((u.number(step)) * (u.number(i)))),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn refresh(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;

        let mut first = Null;

        let mut count = Number(0.0);
        {
            let iteration_values = u.get(this, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if u.truth(u.get(row, "ready")?) {
                    count = Number(f64::from(u.int(Number((u.number(count)) + 1.0))));
                }
            }
        }
        u.set(u.get(this, "button")?, "visible", {
            let test = {
                let test = Flag(u.equals(u.path(this, &["content", "currentFrame"])?, Number(3.0)));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.path(this, &["navigation", "length"])?, Number(2.0)))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(count, Number(0.0), Comparison::Greater))
            }
        })?;
        if !(u.truth(u.path(this, &["button", "visible"])?)) {
            u.send(this, "close", &[])?;
            return Ok(Undefined);
        }
        u.send(this, "roomForButton", &[])?;
        u.set(
            u.get(this, "button")?,
            "label",
            u.at(
                u.get(this, "navigation")?,
                if u.get(this, "hidden")?.missing() {
                    Number(0.0)
                } else {
                    Number(1.0)
                },
            )?,
        )?;
        if u.get(this, "hidden")?.missing() {
            return Ok(Undefined);
        }
        u.send(this, "cover", &[])?;
        u.set(u.get(this, "panel")?, "visible", Flag(true))?;
        let right = Number(
            (u.number(u.path(this, &["button", "x"])?))
                - (u.number(u.path(this, &["panel", "x"])?)),
        );
        let width = Number(u.number(u.path(this, &["button", "width"])?));
        u.set(
            u.get(this, "heading")?,
            "y",
            u.set(u.get(this, "title")?, "y", Number(1.0))?,
        )?;
        u.set(u.get(this, "title")?, "x", right)?;
        let step = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(54.0),
                u.send(
                    u.class("Math")?,
                    "floor",
                    &[Number(
                        ((u.number(u.path(this, &["button", "y"])?)) - (46.0)) / (u.number(count)),
                    )],
                )?,
            ],
        )?));
        let mut top = Number(
            (u.number(u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    ((u.number(u.plus(u.path(this, &["button", "y"])?, Number(35.0))))
                        - ((u.number(step)) * ((u.number(count)) - (1.0))))
                        / (2.0),
                )],
            )?)) - (12.0),
        );
        {
            let iteration_values = u.get(this, "rows")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.set(row, "visible", u.get(row, "ready")?)?;
                if !(u.truth(u.get(row, "visible")?)) {
                    continue;
                }
                if first.missing() {
                    first = row;
                }
                u.set(row, "y", top)?;
                top = Number(u.number(u.plus(top, step)));
            }
        }
        let mid = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number((u.number(u.plus(right, width))) / (2.0))],
        )?));
        u.send(u.path(this, &["ink", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["ink", "graphics"])?,
            "beginFill",
            &[Number(9938850.0), Number(0.3)],
        )?;
        u.send(
            u.path(this, &["ink", "graphics"])?,
            "drawRect",
            &[Number(0.0), Number(32.0), width, Number(1.0)],
        )?;
        u.send(
            u.path(this, &["ink", "graphics"])?,
            "drawRect",
            &[right, Number(32.0), width, Number(1.0)],
        )?;
        u.send(
            u.path(this, &["ink", "graphics"])?,
            "drawRect",
            &[
                mid,
                Number(0.0),
                Number(1.0),
                u.plus(
                    u.path(this, &["button", "y"])?,
                    u.path(this, &["button", "height"])?,
                ),
            ],
        )?;
        u.send(
            u.path(this, &["ink", "graphics"])?,
            "drawRect",
            &[
                right,
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number((u.number(u.path(this, &["button", "y"])?)) - (47.0))],
                )?,
                width,
                Number(1.0),
            ],
        )?;
        u.send(u.path(this, &["ink", "graphics"])?, "endFill", &[])?;
        u.send(
            this,
            "explain",
            &[
                if (u.truth(u.get(this, "current")?))
                    && (u.truth(u.path(this, &["current", "ready"])?))
                {
                    u.get(this, "current")?
                } else {
                    first
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn explain(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);

        if (!(u.truth(u.path(this, &["panel", "visible"])?))) || (row.missing()) {
            return Ok(Undefined);
        }
        u.set(this, "current", row)?;
        let text = u.send(u.get(row, "hint")?, "split", &[u.text("\x0a")])?;
        let right = Number(u.number(u.path(this, &["title", "x"])?));
        let width = Number(u.number(u.path(this, &["button", "width"])?));
        u.send(u.path(this, &["mark", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["mark", "graphics"])?,
            "beginFill",
            &[Number(10399384.0), Number(0.12)],
        )?;
        u.send(
            u.path(this, &["mark", "graphics"])?,
            "drawRect",
            &[
                Number(-4.0),
                Number((u.number(u.get(row, "y")?)) - (7.0)),
                u.plus(width, Number(8.0)),
                Number(38.0),
            ],
        )?;
        u.send(u.path(this, &["mark", "graphics"])?, "endFill", &[])?;
        u.send(
            u.path(this, &["mark", "graphics"])?,
            "beginFill",
            &[u.get(u.class("SrpExtraEffects")?, "PLUS")?, Number(0.9)],
        )?;
        u.send(
            u.path(this, &["mark", "graphics"])?,
            "drawRect",
            &[
                Number(-5.0),
                Number((u.number(u.get(row, "y")?)) - (7.0)),
                Number(2.0),
                Number(38.0),
            ],
        )?;
        u.send(u.path(this, &["mark", "graphics"])?, "endFill", &[])?;
        u.set(
            u.get(this, "title")?,
            "text",
            u.path(row, &["picker", "label"])?,
        )?;
        u.send(
            u.class("SrpExtraEffects")?,
            "line",
            &[
                u.get(this, "detail")?,
                right,
                if u.truth(u.get(u.at(u.get(this, "rows")?, Number(0.0))?, "visible")?) {
                    u.get(u.at(u.get(this, "rows")?, Number(0.0))?, "y")?
                } else {
                    Number(52.0)
                },
                width,
                u.at(text, Number(0.0))?,
            ],
        )?;
        u.send(
            u.class("SrpExtraEffects")?,
            "line",
            &[
                u.get(this, "timing")?,
                right,
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number((u.number(u.path(this, &["button", "y"])?)) - (37.0))],
                )?,
                width,
                u.at(
                    u.get(this, "notices")?,
                    u.send(u.get(this, "rows")?, "indexOf", &[row])?,
                )?,
            ],
        )?;
        let mut y = Number(u.number(u.add(&[
            u.path(this, &["detail", "y"])?,
            u.path(this, &["detail", "height"])?,
            Number(18.0),
        ])));
        u.send(
            u.class("SrpExtraEffects")?,
            "line",
            &[
                u.get(this, "plus")?,
                right,
                Number((u.number(y)) - (2.0)),
                Number(19.0),
                u.text("+"),
            ],
        )?;
        u.send(
            u.class("SrpExtraEffects")?,
            "line",
            &[
                u.get(this, "benefit")?,
                u.plus(right, Number(22.0)),
                y,
                Number((u.number(width)) - (22.0)),
                u.send(
                    u.string(u.at(text, Number(1.0))?),
                    "replace",
                    &[u.pattern("^\\+ ", "")?, u.text("")],
                )?,
            ],
        )?;
        y = Number(u.number(u.plus(
            y,
            u.plus(u.path(this, &["benefit", "height"])?, Number(14.0)),
        )));
        u.send(
            u.class("SrpExtraEffects")?,
            "line",
            &[
                u.get(this, "minus")?,
                right,
                Number((u.number(y)) - (2.0)),
                Number(19.0),
                u.text("-"),
            ],
        )?;
        u.send(
            u.class("SrpExtraEffects")?,
            "line",
            &[
                u.get(this, "cost")?,
                u.plus(right, Number(22.0)),
                y,
                Number((u.number(width)) - (22.0)),
                u.send(
                    u.string(u.at(text, Number(2.0))?),
                    "replace",
                    &[u.pattern("^- ", "")?, u.text("")],
                )?,
            ],
        )?;
        u.set(
            u.get(this, "requirement")?,
            "visible",
            Flag(!u.get(row, "need")?.missing()),
        )?;
        if u.truth(u.path(this, &["requirement", "visible"])?) {
            u.send(
                u.class("SrpExtraEffects")?,
                "line",
                &[
                    u.get(this, "requirement")?,
                    right,
                    u.add(&[
                        u.path(this, &["cost", "y"])?,
                        u.path(this, &["cost", "height"])?,
                        Number(14.0),
                    ]),
                    width,
                    u.get(row, "need")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn line(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let width = Number(u.number(Value::arg(args, 3)));
        let text = u.coerce(Value::arg(args, 4), Kind::String);
        u.set(field, "x", x)?;
        u.set(field, "y", y)?;
        u.set(field, "width", width)?;
        u.set(field, "text", text)?;
        u.set(
            field,
            "height",
            u.plus(
                u.send(u.class("Math")?, "ceil", &[u.get(field, "textHeight")?])?,
                Number(5.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TONE", u.text("srp_tone_mapping"))?;
        u.set(this, "HDR", u.text("srp_hdr_output"))?;
        u.set(
            this,
            "NAMES",
            u.list(&[
                u.text("srp_sun_contact"),
                u.text("srp_specular_aa"),
                u.text("srp_wide_bloom"),
                u.text("srp_smooth_reflections"),
                u.get(this, "TONE")?,
                u.get(this, "HDR")?,
            ]),
        )?;
        u.set(this, "LABEL", Number(14015960.0))?;
        u.set(this, "BODY", Number(12174529.0))?;
        u.set(this, "PLUS", Number(12309140.0))?;
        u.set(this, "MINUS", Number(14858114.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        let restore = Value::arg(args, 1);
        let mut name: Value;
        let mut row: Value;
        u.set(this, "panel", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "ink", u.construct(u.class("Shape")?, &[])?)?;
        u.set(this, "mark", u.construct(u.class("Shape")?, &[])?)?;
        u.set(this, "rows", u.list(&[]))?;
        u.set(this, "navigation", u.list(&[]))?;
        u.set(this, "choices", u.list(&[]))?;
        u.set(this, "notices", u.list(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(this, "restore", restore)?;
        u.set(this, "button", u.construct(u.class("SetingsButton")?, &[])?)?;
        u.set(u.get(this, "button")?, "name", u.text("_srp_show_effects"))?;
        u.set(u.get(this, "button")?, "focusable", Flag(true))?;
        u.set(u.get(this, "button")?, "toggle", Flag(false))?;
        u.set(u.get(this, "button")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "button")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "button")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "button")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "toggle")?],
        )?;
        u.set(u.get(this, "panel")?, "name", u.text("_srp_effects_page"))?;
        u.set(u.get(this, "panel")?, "visible", Flag(false))?;
        u.set(u.get(this, "panel")?, "mouseEnabled", Flag(false))?;
        u.send(u.get(this, "panel")?, "addChild", &[u.get(this, "ink")?])?;
        u.send(u.get(this, "panel")?, "addChild", &[u.get(this, "mark")?])?;
        u.send(content, "addChild", &[u.get(this, "panel")?])?;
        u.send(content, "addChild", &[u.get(this, "button")?])?;
        u.set(
            this,
            "heading",
            u.send(
                this,
                "field",
                &[
                    u.text("heading"),
                    u.get(u.class("SrpExtraEffects")?, "LABEL")?,
                    Number(18.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "title",
            u.send(
                this,
                "field",
                &[
                    u.text("title"),
                    u.get(u.class("SrpExtraEffects")?, "LABEL")?,
                    Number(18.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "detail",
            u.send(
                this,
                "field",
                &[
                    u.text("detail"),
                    u.get(u.class("SrpExtraEffects")?, "BODY")?,
                    Number(16.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "plus",
            u.send(
                this,
                "field",
                &[
                    u.text("plus"),
                    u.get(u.class("SrpExtraEffects")?, "PLUS")?,
                    Number(18.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "minus",
            u.send(
                this,
                "field",
                &[
                    u.text("minus"),
                    u.get(u.class("SrpExtraEffects")?, "MINUS")?,
                    Number(18.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "benefit",
            u.send(
                this,
                "field",
                &[
                    u.text("benefit"),
                    u.get(u.class("SrpExtraEffects")?, "PLUS")?,
                    Number(16.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "cost",
            u.send(
                this,
                "field",
                &[
                    u.text("cost"),
                    u.get(u.class("SrpExtraEffects")?, "MINUS")?,
                    Number(16.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "requirement",
            u.send(
                this,
                "field",
                &[
                    u.text("need"),
                    u.get(u.class("SrpExtraEffects")?, "MINUS")?,
                    Number(15.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "timing",
            u.send(
                this,
                "field",
                &[
                    u.text("timing"),
                    u.get(u.class("SrpExtraEffects")?, "BODY")?,
                    Number(15.0),
                ],
            )?,
        )?;
        {
            let iteration_values = u.get(u.class("SrpExtraEffects")?, "NAMES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                row = u.construct(u.class("SrpEffectChoice")?, &[name])?;
                u.set(row, "focusRow", u.get(this, "explain")?)?;
                u.send(u.get(this, "rows")?, "push", &[row])?;
                u.send(u.get(this, "panel")?, "addChild", &[row])?;
            }
        }
        Ok(Undefined)
    }
}

pub mod srp_field_of_view {
    use super::*;
    pub const SRP_FIELD_OF_VIEW: Panel = Panel {
        name: "SrpFieldOfView",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("FRAME", Kind::Int),
            Field("DEFAULT", Kind::Number),
        ],
        instance: &[
            Field("slider", Kind::Reference),
            Field("content", Kind::Reference),
            Field("saved", Kind::Int),
            Method("place", place),
            Method("answer", answer),
            Method("layout", layout),
            Read("pending", get_pending),
            Method("save", save),
            Method("revert", revert),
            Method("degrees", degrees),
            Method("shown", shown),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "slider")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "shown", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpFieldOfView")?, "FRAME")?,
        ) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpFieldOfView")?, "NAME")?, Null],
            )?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        if (((u.compare(u.get(values, "length")?, Number(5.0), Comparison::Less))
            || (!u.equals(
                u.at(values, Number(0.0))?,
                u.get(u.class("SrpFieldOfView")?, "NAME")?,
            )))
            || (!(u.compare(
                Number(f64::from(u.int(u.at(values, Number(3.0))?))),
                Number(0.0),
                Comparison::Greater,
            ))))
            || (!(u.compare(
                Number(f64::from(u.int(u.at(values, Number(4.0))?))),
                Number(f64::from(u.int(u.at(values, Number(3.0))?))),
                Comparison::GreaterEqual,
            )))
        {
            return Ok(Undefined);
        }
        let label = u.coerce(u.at(values, Number(1.0))?, Kind::String);
        u.set(
            u.get(this, "slider")?,
            "label",
            if (u.compare(u.get(label, "length")?, Number(0.0), Comparison::Greater))
                && (!u.equals(
                    u.send(
                        label,
                        "charAt",
                        &[Number((u.number(u.get(label, "length")?)) - (1.0))],
                    )?,
                    u.text(":"),
                ))
            {
                u.plus(label, u.text(":"))
            } else {
                label
            },
        )?;
        u.set(
            u.get(this, "slider")?,
            "dataProvider",
            u.record(&[
                (
                    "minimum",
                    Number(f64::from(u.int(u.at(values, Number(3.0))?))),
                ),
                (
                    "maximum",
                    Number(f64::from(u.int(u.at(values, Number(4.0))?))),
                ),
                ("snapInterval", Number(1.0)),
            ]),
        )?;
        u.set(
            this,
            "saved",
            Number(f64::from(u.int(u.at(values, Number(2.0))?))),
        )?;
        u.send(this, "revert", &[])?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let heading = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let top = Number(u.number(Value::arg(args, 2)));
        u.send(
            u.class("SrpLanguage")?,
            "restyle",
            &[u.path(this, &["slider", "textField"])?, heading],
        )?;
        u.set(u.get(this, "slider")?, "x", x)?;
        u.set(
            u.get(this, "slider")?,
            "y",
            Number((u.number(top)) - (u.number(u.path(this, &["slider", "textField", "y"])?))),
        )?;
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.send(this, "degrees", &[])?, u.get(this, "saved")?))
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(this, "saved", u.send(this, "degrees", &[])?)?;
        u.send(
            u.class("SrpExe")?,
            "call",
            &[
                u.get(u.class("SrpFieldOfView")?, "NAME")?,
                u.string(u.get(this, "saved")?),
            ],
        )?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater) {
            u.set(
                u.get(this, "slider")?,
                "selectedIndex",
                u.get(this, "saved")?,
            )?;
        }
        Ok(Undefined)
    }

    fn degrees(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "round",
            &[u.path(this, &["slider", "selectedIndex"])?],
        )?))))
    }

    fn shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "slider")?, "visible", {
            let test = Flag(u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(u.class("SrpFieldOfView")?, "FRAME")?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater))
            }
        })?;
        u.set(u.get(this, "slider")?, "alpha", Number(1.0))?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("uro_fov"))?;
        u.set(this, "FRAME", Number(1.0))?;
        u.set(this, "DEFAULT", Number(65.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.set(this, "saved", Number(-1.0))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "slider",
            u.construct(u.class("SrvOptionSlider")?, &[])?,
        )?;
        u.set(u.get(this, "slider")?, "name", u.text("_srp_fov"))?;
        u.set(
            u.get(this, "slider")?,
            "defaultValue",
            u.get(u.class("SrpFieldOfView")?, "DEFAULT")?,
        )?;
        u.set(u.get(this, "slider")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "slider")?])?;
        Ok(Undefined)
    }
}

pub mod srp_frame_limit {
    use super::*;
    pub const SRP_FRAME_LIMIT: Panel = Panel {
        name: "SrpFrameLimit",
        base: "SrpGraphicsList",
        interfaces: &[],
        shared: &[Field("NAME", Kind::String)],
        instance: &[],
        start: Some(init_shared),
        create: Some(build),
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srp_dxvk_frame_limit"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.base_init(
            this,
            "SrpGraphicsList",
            &[
                content,
                u.get(u.class("SrpFrameLimit")?, "NAME")?,
                u.text("_srp_frame_limit"),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod srp_graphics_list {
    use super::*;
    pub const SRP_GRAPHICS_LIST: Panel = Panel {
        name: "SrpGraphicsList",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("command", Kind::String),
            Field("menu", Kind::Reference),
            Field("saved", Kind::String),
            Field("running", Kind::String),
            Method("listen", listen),
            Method("answer", answer),
            Method("unavailable", unavailable),
            Read("ready", get_ready),
            Read("pending", get_pending),
            Read("restart", get_restart),
            Method("save", save),
            Method("revert", revert),
            Method("layout", layout),
        ],
        start: None,
        create: Some(build),
    };

    fn listen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let handler = Value::arg(args, 0);
        u.send(
            u.get(this, "menu")?,
            "addEventListener",
            &[u.text("listIndexChange"), handler],
        )?;
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if u.compare(u.get(values, "length")?, Number(5.0), Comparison::Less) {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "menu")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.send(values, "slice", &[Number(4.0)])?],
            )?,
        )?;
        u.set(
            u.get(this, "menu")?,
            "menuRowCount",
            Number((u.number(u.get(values, "length")?)) - (4.0)),
        )?;
        u.set(u.get(this, "menu")?, "label", u.at(values, Number(1.0))?)?;
        u.set(this, "saved", u.at(values, Number(2.0))?)?;
        u.set(this, "running", u.at(values, Number(3.0))?)?;
        u.set(
            u.get(this, "menu")?,
            "selectedIndex",
            Number(f64::from(u.int(u.get(this, "saved")?))),
        )?;
        Ok(Undefined)
    }

    fn unavailable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "saved", u.set(this, "running", u.text(""))?)?;
        u.set(u.get(this, "menu")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn get_ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.equals(u.get(this, "saved")?, u.text(""))))
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.equals(u.get(this, "saved")?, u.text("")));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.string(u.path(this, &["menu", "selectedIndex"])?),
                    u.get(this, "saved")?,
                ))
            }
        })))
    }

    fn get_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(
            !u.equals(u.get(this, "saved")?, u.get(this, "running")?),
        ))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "pending")?) {
            u.set(
                this,
                "saved",
                u.string(u.path(this, &["menu", "selectedIndex"])?),
            )?;
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(this, "command")?, u.get(this, "saved")?],
            )?;
        }
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.get(this, "saved")?, u.text("")) {
            u.set(
                u.get(this, "menu")?,
                "selectedIndex",
                Number(f64::from(u.int(u.get(this, "saved")?))),
            )?;
        }
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        let y = Number(u.number(Value::arg(args, 1)));
        u.set(u.get(this, "menu")?, "x", u.get(row, "x")?)?;
        u.set(u.get(this, "menu")?, "y", y)?;
        u.set(u.get(this, "menu")?, "width", u.get(row, "width")?)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        let command = u.coerce(Value::arg(args, 1), Kind::String);
        let instance_name = u.coerce(Value::arg(args, 2), Kind::String);
        u.set(this, "saved", u.text(""))?;
        u.set(this, "running", u.text(""))?;
        u.base_init(this, "Object", &[])?;
        u.set(
            this,
            "menu",
            u.construct(u.class("DropdownMenuSkinnedLabel")?, &[])?,
        )?;
        u.set(this, "command", command)?;
        u.set(u.get(this, "menu")?, "name", instance_name)?;
        u.send(
            u.class("SrpRendererChoice")?,
            "style",
            &[u.get(this, "menu")?],
        )?;
        u.set(u.get(this, "menu")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "menu")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "menu")?])?;
        Ok(Undefined)
    }
}

pub mod srp_hit_marker_choice {
    use super::*;
    pub const SRP_HIT_MARKER_CHOICE: Panel = Panel {
        name: "SrpHitMarkerChoice",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("GAMEPLAY_FRAME", Kind::Int),
            Field("CHOICES", Kind::Int),
            Field("MENU_WIDTH", Kind::Number),
        ],
        instance: &[
            Field("menu", Kind::Reference),
            Field("content", Kind::Reference),
            Field("saved", Kind::Int),
            Method("place", place),
            Method("answer", answer),
            Read("pending", get_pending),
            Method("save", save),
            Method("revert", revert),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "menu")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "show", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpHitMarkerChoice")?, "GAMEPLAY_FRAME")?,
        ) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpHitMarkerChoice")?, "NAME")?, Null],
            )?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if ((u.compare(
            u.get(values, "length")?,
            u.plus(
                Number(3.0),
                u.get(u.class("SrpHitMarkerChoice")?, "CHOICES")?,
            ),
            Comparison::Less,
        )) || (!(u.truth(u.send(
            u.pattern("^[0-9]$", "")?,
            "test",
            &[u.at(values, Number(1.0))?],
        )?))))
            || (u.compare(
                Number(f64::from(u.int(u.at(values, Number(1.0))?))),
                u.get(u.class("SrpHitMarkerChoice")?, "CHOICES")?,
                Comparison::GreaterEqual,
            ))
        {
            return Ok(Undefined);
        }
        u.set(
            this,
            "saved",
            Number(f64::from(u.int(u.at(values, Number(1.0))?))),
        )?;
        u.set(
            u.get(this, "menu")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.send(
                    values,
                    "slice",
                    &[
                        Number(3.0),
                        u.plus(
                            Number(3.0),
                            u.get(u.class("SrpHitMarkerChoice")?, "CHOICES")?,
                        ),
                    ],
                )?],
            )?,
        )?;
        u.set(
            u.get(this, "menu")?,
            "menuRowCount",
            u.get(u.class("SrpHitMarkerChoice")?, "CHOICES")?,
        )?;
        u.send(this, "revert", &[])?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.equals(u.get(this, "saved")?, Number(-1.0)));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.path(this, &["menu", "selectedIndex"])?,
                    u.get(this, "saved")?,
                ))
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(this, "saved", u.path(this, &["menu", "selectedIndex"])?)?;
        u.send(
            u.class("SrpExe")?,
            "call",
            &[
                u.get(u.class("SrpHitMarkerChoice")?, "NAME")?,
                u.string(u.get(this, "saved")?),
            ],
        )?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.get(this, "saved")?, Number(-1.0)) {
            u.set(u.get(this, "menu")?, "selectedIndex", u.get(this, "saved")?)?;
        }
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "menu")?, "visible", {
            let test = Flag(u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(u.class("SrpHitMarkerChoice")?, "GAMEPLAY_FRAME")?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "saved")?, Number(-1.0)))
            }
        })?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srp_hide_hit_markers"))?;
        u.set(this, "GAMEPLAY_FRAME", Number(1.0))?;
        u.set(this, "CHOICES", Number(3.0))?;
        u.set(this, "MENU_WIDTH", Number(184.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.set(this, "saved", Number(-1.0))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "menu",
            u.construct(u.class("DropdownMenuSkinned")?, &[])?,
        )?;
        u.set(u.get(this, "menu")?, "name", u.text("_srp_hit_markers"))?;
        u.set(u.get(this, "menu")?, "autoSize", u.text("none"))?;
        u.set(
            u.get(this, "menu")?,
            "dropdown",
            u.text("OptionScrollingList"),
        )?;
        u.set(
            u.get(this, "menu")?,
            "itemRenderer",
            u.text("OptionsListRenderer"),
        )?;
        u.set(u.get(this, "menu")?, "menuDirection", u.text("down"))?;
        u.set(u.get(this, "menu")?, "menuMargin", Number(0.0))?;
        u.set(u.get(this, "menu")?, "menuRowsFixed", Flag(false))?;
        u.set(
            u.get(this, "menu")?,
            "menuWidth",
            u.get(u.class("SrpHitMarkerChoice")?, "MENU_WIDTH")?,
        )?;
        u.set(u.get(this, "menu")?, "menuWrapping", u.text("normal"))?;
        u.set(u.get(this, "menu")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "menu")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "menu")?,
            "width",
            u.get(u.class("SrpHitMarkerChoice")?, "MENU_WIDTH")?,
        )?;
        u.set(u.get(this, "menu")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "menu")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "menu")?])?;
        Ok(Undefined)
    }
}

pub mod srp_hold_time {
    use super::*;
    pub const SRP_HOLD_TIME: Panel = Panel {
        name: "SrpHoldTime",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("FRAME", Kind::Int),
            Field("STEP", Kind::Number),
        ],
        instance: &[
            Field("slider", Kind::Reference),
            Field("content", Kind::Reference),
            Field("saved", Kind::Int),
            Field("byDefault", Kind::Number),
            Method("place", place),
            Method("answer", answer),
            Read("visible", get_visible),
            Read("pending", get_pending),
            Method("save", save),
            Method("toDefault", to_default),
            Method("revert", revert),
            Method("hundredths", hundredths),
            Method("shown", shown),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "shown", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpHoldTime")?, "FRAME")?,
        ) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpHoldTime")?, "NAME")?, Null],
            )?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if (((u.compare(u.get(values, "length")?, Number(6.0), Comparison::Less))
            || (!u.equals(
                u.at(values, Number(0.0))?,
                u.get(u.class("SrpHoldTime")?, "NAME")?,
            )))
            || (!(u.compare(
                Number(f64::from(u.int(u.at(values, Number(3.0))?))),
                Number(0.0),
                Comparison::Greater,
            ))))
            || (!(u.compare(
                Number(f64::from(u.int(u.at(values, Number(4.0))?))),
                Number(f64::from(u.int(u.at(values, Number(3.0))?))),
                Comparison::GreaterEqual,
            )))
        {
            return Ok(Undefined);
        }
        u.set(u.get(this, "slider")?, "label", u.at(values, Number(1.0))?)?;
        u.set(
            u.get(this, "slider")?,
            "dataProvider",
            u.record(&[
                (
                    "minimum",
                    Number((f64::from(u.int(u.at(values, Number(3.0))?))) / (100.0)),
                ),
                (
                    "maximum",
                    Number((f64::from(u.int(u.at(values, Number(4.0))?))) / (100.0)),
                ),
                ("snapInterval", u.get(u.class("SrpHoldTime")?, "STEP")?),
            ]),
        )?;
        u.set(
            this,
            "byDefault",
            Number((f64::from(u.int(u.at(values, Number(5.0))?))) / (100.0)),
        )?;
        u.set(
            u.get(this, "slider")?,
            "defaultValue",
            u.get(this, "byDefault")?,
        )?;
        u.set(
            this,
            "saved",
            Number(f64::from(u.int(u.at(values, Number(2.0))?))),
        )?;
        u.send(this, "revert", &[])?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn get_visible(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.path(this, &["slider", "visible"])?)))
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.send(this, "hundredths", &[])?, u.get(this, "saved")?))
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(this, "saved", u.send(this, "hundredths", &[])?)?;
        u.send(
            u.class("SrpExe")?,
            "call",
            &[
                u.get(u.class("SrpHoldTime")?, "NAME")?,
                u.string(u.get(this, "saved")?),
            ],
        )?;
        Ok(Undefined)
    }

    fn to_default(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater))
            && (u.compare(u.get(this, "byDefault")?, Number(0.0), Comparison::Greater))
        {
            u.set(
                u.get(this, "slider")?,
                "selectedIndex",
                u.get(this, "byDefault")?,
            )?;
        }
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater) {
            u.set(
                u.get(this, "slider")?,
                "selectedIndex",
                Number((u.number(u.get(this, "saved")?)) / (100.0)),
            )?;
        }
        Ok(Undefined)
    }

    fn hundredths(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                (u.number(u.path(this, &["slider", "selectedIndex"])?)) * (100.0),
            )],
        )?))))
    }

    fn shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "slider")?, "visible", {
            let test = Flag(u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(u.class("SrpHoldTime")?, "FRAME")?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater))
            }
        })?;
        u.set(u.get(this, "slider")?, "alpha", Number(1.0))?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srp_hold_time"))?;
        u.set(this, "FRAME", Number(2.0))?;
        u.set(this, "STEP", Number(0.05))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.set(this, "saved", Number(-1.0))?;
        u.set(this, "byDefault", Number(0.0))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "slider",
            u.construct(u.class("SrvOptionSlider")?, &[])?,
        )?;
        u.set(
            u.get(this, "slider")?,
            "name",
            u.plus(u.text("_"), u.get(u.class("SrpHoldTime")?, "NAME")?),
        )?;
        u.set(u.get(this, "slider")?, "editable", Flag(true))?;
        u.send(u.get(this, "slider")?, "spanLabel", &[])?;
        u.set(
            u.get(this, "slider")?,
            "typedStep",
            u.get(u.class("SrpHoldTime")?, "STEP")?,
        )?;
        u.set(u.get(this, "slider")?, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod srp_keys_window {
    use super::*;
    pub const SRP_KEYS_WINDOW: Panel = Panel {
        name: "SrpKeysWindow",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("BUTTON", Kind::String),
            Field("BUTTON_HEIGHT", Kind::Number),
            Field("BUTTON_GAP", Kind::Number),
            Field("KEYS_FRAME", Kind::Int),
            Field("KINDS", Kind::Reference),
            Field("selector", Kind::Reference),
            Field("UNBIND", Kind::Int),
            Field("KEYBOARD", Kind::Reference),
            Field("DESK_UNITS", Kind::Number),
            Field("DESK_ROWS", Kind::Number),
            Field("MOUSE_GAP", Kind::Number),
            Field("MOUSE_UNITS", Kind::Number),
            Field("MOUSE", Kind::Reference),
            Field("MOUSE_HEIGHT", Kind::Number),
            Field("MAX_UNIT", Kind::Number),
            Field("MIN_UNIT", Kind::Number),
            Field("MAX_WIDTH", Kind::Number),
            Field("FRAME_LEFT", Kind::Number),
            Field("FRAME_RIGHT", Kind::Number),
            Field("FRAME_TOP", Kind::Number),
            Field("FRAME_BOTTOM", Kind::Number),
            Field("TITLE_Y", Kind::Number),
            Field("CLOSE_RIGHT", Kind::Number),
            Field("CLOSE_SCALE", Kind::Number),
            Field("SIDE", Kind::Number),
            Field("SPACE", Kind::Number),
            Field("MARGIN", Kind::Number),
            Field("CHIP_HEIGHT", Kind::Number),
            Field("LIST_ROW", Kind::Number),
            Field("LIST_HEADING", Kind::Number),
            Field("LIST_GAP", Kind::Number),
            Field("LIST_COLUMN", Kind::Number),
            Field("KEY_BOX", Kind::Number),
            Field("KEY_FONT", Kind::Number),
            Field("MIN_ACTION_SIZE", Kind::Number),
            Field("HEADING_COLOUR", Kind::Uint),
            Field("INK", Kind::Uint),
            Field("FADED", Kind::Number),
            Field("BOX_FILL", Kind::Uint),
            Field("BOX_EDGE", Kind::Uint),
            Field("BOX_EDGE_FREE", Kind::Uint),
            Field("AWAITED", Kind::Uint),
            Field("HOLD_INK", Kind::Uint),
            Field("HOLD_INDENT", Kind::Number),
            Field("REFUSED", Kind::Uint),
            Field("SHARED_INK", Kind::Uint),
            Method("kindOf", kind_of),
            Method("empty", empty),
            Method("flow", flow),
            Method("columnHeight", column_height),
            Method("listColumns", list_columns),
            Method("sized", sized),
            Method("actionsOf", actions_of),
            Method("kindsOf", kinds_of),
            Method("label", label),
            Method("fitLine", fit_line),
            Method("keyboard", keyboard),
        ],
        instance: &[
            Field("button", Kind::Reference),
            Field("content", Kind::Reference),
            Field("keys", Kind::Reference),
            Field("title", Kind::String),
            Field("kindNames", Kind::Reference),
            Field("binder", Kind::Reference),
            Field("byCode", Kind::Reference),
            Field("rowKeys", Kind::Reference),
            Field("awaited", Kind::Reference),
            Field("holdActions", Kind::Reference),
            Field("holdKeys", Kind::Reference),
            Field("tapActions", Kind::Reference),
            Field("awaitedHold", Kind::Int),
            Field("refusedKey", Kind::String),
            Field("holdsPending", Kind::Boolean),
            Field("holdMark", Kind::String),
            Field("moveQuestion", Kind::String),
            Field("keyHold", Kind::String),
            Field("backdrop", Kind::Reference),
            Field("panel", Kind::Reference),
            Field("frame", Kind::Reference),
            Field("titleField", Kind::Reference),
            Field("closeButton", Kind::Reference),
            Field("body", Kind::Reference),
            Field("chips", Kind::Reference),
            Field("keyViews", Kind::Reference),
            Field("rowViews", Kind::Reference),
            Field("unit", Kind::Number),
            Field("keyUses", Kind::Reference),
            Field("keyBox", Kind::Number),
            Field("holdSlider", Kind::Reference),
            Field("legendSize", Kind::Number),
            Field("actionSize", Kind::Number),
            Method("texts", texts),
            Method("place", place),
            Method("layout", layout),
            Method("rows", rows),
            Method("refresh", refresh),
            Method("onRefresh", on_refresh),
            Method("answerKeys", answer_keys),
            Method("askMove", ask_move),
            Write("holdTime", set_hold_time),
            Read("open", get_open),
            Method("close", close),
            Method("show", show),
            Method("onOpen", on_open),
            Method("onClose", on_close),
            Method("onBackdrop", on_backdrop),
            Method("onResize", on_resize),
            Method("clear", clear),
            Method("shownRows", shown_rows),
            Method("sections", sections),
            Method("holdRow", hold_row),
            Method("holdsByKey", holds_by_key),
            Method("canHold", can_hold),
            Method("heldBy", held_by),
            Method("build", build),
            Method("keyName", key_name),
            Method("rowsByKey", rows_by_key),
            Method("capsOf", caps_of),
            Method("drawCaps", draw_caps),
            Method("inner", inner),
            Method("legendOf", legend_of),
            Method("holdsOf", holds_of),
            Method("drawMouse", draw_mouse),
            Method("cap", cap),
            Method("paintCap", paint_cap),
            Method("legend", legend),
            Method("onChipOver", on_chip_over),
            Method("onChipOut", on_chip_out),
            Method("focus", focus),
            Method("drawLists", draw_lists),
            Method("listHeading", list_heading),
            Method("usesOf", uses_of),
            Method("listRow", list_row),
            Method("paintShared", paint_shared),
            Method("paintRow", paint_row),
            Method("pressKey", press_key),
            Method("pressHold", press_hold),
            Method("endHoldWait", end_hold_wait),
            Method("startWait", start_wait),
            Method("onWaitEnd", on_wait_end),
            Method("redrawWait", redraw_wait),
            Method("drawFrame", draw_frame),
            Method("text", text),
        ],
        start: Some(init_shared),
        create: Some(build_2),
    };

    fn kind_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let action = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut k = Number(0.0);
        while u.compare(k, u.path(this, &["KINDS", "length"])?, Comparison::Less) {
            u.iteration()?;
            if !u.equals(
                u.send(
                    u.get(u.at(u.get(this, "KINDS")?, k)?, "ids")?,
                    "indexOf",
                    &[action],
                )?,
                Number(-1.0),
            ) {
                return Ok(Number(f64::from(u.int(k))));
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(Number(-1.0)))))
    }

    fn texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let label = u.coerce(Value::arg(args, 0), Kind::String);
        let kinds = Value::arg(args, 1);
        u.set(this, "title", label)?;
        u.set(this, "kindNames", kinds)?;
        u.set(u.get(this, "button")?, "label", label)?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "button")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let defaults = Value::arg(args, 0);
        let left = Number(u.number(Value::arg(args, 1)));
        let right = Number(u.number(Value::arg(args, 2)));
        let top = Number(u.number(Value::arg(args, 3)));
        u.set(
            u.get(this, "button")?,
            "x",
            u.send(u.class("Math")?, "round", &[left])?,
        )?;
        u.set(
            u.get(this, "button")?,
            "width",
            u.send(
                u.class("Math")?,
                "round",
                &[Number((u.number(right)) - (u.number(left)))],
            )?,
        )?;
        u.set(
            u.get(this, "button")?,
            "y",
            u.send(u.class("Math")?, "round", &[top])?,
        )?;
        u.set(defaults, "x", u.path(this, &["button", "x"])?)?;
        u.set(defaults, "width", u.path(this, &["button", "width"])?)?;
        u.set(
            defaults,
            "y",
            u.add(&[
                u.path(this, &["button", "y"])?,
                u.get(u.class("SrpKeysWindow")?, "BUTTON_HEIGHT")?,
                u.get(u.class("SrpKeysWindow")?, "BUTTON_GAP")?,
            ]),
        )?;
        Ok(Undefined)
    }

    fn rows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let keys = Value::arg(args, 0);
        u.set(this, "keys", keys)?;
        if u.truth(u.get(this, "open")?) {
            u.send(this, "build", &[])?;
        }
        Ok(Undefined)
    }

    fn refresh(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "open")?) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onRefresh")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_refresh(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onRefresh")?,
            ],
        )?;
        if u.truth(u.get(this, "open")?) {
            u.send(u.class("SrpExe")?, "call", &[u.text("srp_keys"), Null])?;
        }
        Ok(Undefined)
    }

    fn answer_keys(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let table = u.coerce(Value::arg(args, 0), Kind::String);

        let mut line: Value;
        let mut fields: Value;
        u.set(this, "binder", u.record(&[]))?;
        u.set(this, "byCode", u.record(&[]))?;
        u.set(this, "rowKeys", u.record(&[]))?;
        u.set(this, "holdActions", u.list(&[]))?;
        u.set(this, "holdKeys", u.record(&[]))?;
        u.set(this, "tapActions", u.record(&[]))?;
        u.set(this, "awaitedHold", Number(-1.0))?;
        u.set(this, "holdsPending", Flag(false))?;
        let mut refused = Number(f64::from(u.int(Number(-1.0))));
        let mut asked = Null;
        {
            let iteration_values = u.send(table, "split", &[u.text("\x0a")])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                line = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                fields = u.send(line, "split", &[u.text("\x09")])?;
                if ((u.equals(u.at(fields, Number(0.0))?, u.text("K")))
                    && (u.equals(u.get(fields, "length")?, Number(4.0))))
                    && (u
                        .at(u.get(this, "binder")?, u.at(fields, Number(1.0))?)?
                        .missing())
                {
                    u.put(
                        u.get(this, "binder")?,
                        u.at(fields, Number(1.0))?,
                        u.record(&[
                            ("code", Number(f64::from(u.int(u.at(fields, Number(2.0))?)))),
                            ("text", u.at(fields, Number(3.0))?),
                        ]),
                    )?;
                    u.put(
                        u.get(this, "byCode")?,
                        Number(f64::from(u.int(u.at(fields, Number(2.0))?))),
                        u.at(fields, Number(1.0))?,
                    )?;
                } else if (u.equals(u.at(fields, Number(0.0))?, u.text("A")))
                    && (u.equals(u.get(fields, "length")?, Number(3.0)))
                {
                    u.put(
                        u.get(this, "rowKeys")?,
                        Number(f64::from(u.int(u.at(fields, Number(1.0))?))),
                        u.at(fields, Number(2.0))?,
                    )?;
                } else if (u.equals(u.at(fields, Number(0.0))?, u.text("H")))
                    && (u.equals(u.get(fields, "length")?, Number(4.0)))
                {
                    u.send(
                        u.get(this, "holdActions")?,
                        "push",
                        &[Number(f64::from(u.int(u.at(fields, Number(1.0))?)))],
                    )?;
                    u.put(
                        u.get(this, "holdKeys")?,
                        Number(f64::from(u.int(u.at(fields, Number(1.0))?))),
                        u.at(fields, Number(2.0))?,
                    )?;
                    if u.equals(u.at(fields, Number(3.0))?, u.text("1")) {
                        u.put(
                            u.get(this, "tapActions")?,
                            Number(f64::from(u.int(u.at(fields, Number(1.0))?))),
                            Flag(true),
                        )?;
                    }
                } else if (u.equals(u.at(fields, Number(0.0))?, u.text("W")))
                    && (u.equals(u.get(fields, "length")?, Number(2.0)))
                {
                    u.set(
                        this,
                        "awaitedHold",
                        Number(f64::from(u.int(u.at(fields, Number(1.0))?))),
                    )?;
                } else if u.equals(u.at(fields, Number(0.0))?, u.text("P")) {
                    u.set(this, "holdsPending", Flag(true))?;
                } else if (u.equals(u.at(fields, Number(0.0))?, u.text("R")))
                    && (u.equals(u.get(fields, "length")?, Number(2.0)))
                {
                    refused = Number(f64::from(
                        u.int(Number(f64::from(u.int(u.at(fields, Number(1.0))?)))),
                    ));
                } else if (u.equals(u.at(fields, Number(0.0))?, u.text("C")))
                    && (u.equals(u.get(fields, "length")?, Number(4.0)))
                {
                    asked = fields;
                } else if (u.equals(u.at(fields, Number(0.0))?, u.text("T")))
                    && (u.equals(u.get(fields, "length")?, Number(3.0)))
                {
                    if u.equals(u.at(fields, Number(1.0))?, u.text("hold")) {
                        u.set(this, "holdMark", u.at(fields, Number(2.0))?)?;
                    } else if u.equals(u.at(fields, Number(1.0))?, u.text("move")) {
                        u.set(this, "moveQuestion", u.at(fields, Number(2.0))?)?;
                    } else if u.equals(u.at(fields, Number(1.0))?, u.text("key")) {
                        u.set(this, "keyHold", u.at(fields, Number(2.0))?)?;
                    }
                }
            }
        }
        u.set(
            this,
            "refusedKey",
            if (!u.equals(refused, Number(-1.0)))
                && (!u.at(u.get(this, "byCode")?, refused)?.missing())
            {
                u.at(u.get(this, "byCode")?, refused)?
            } else {
                u.text("")
            },
        )?;
        if u.truth(u.get(this, "open")?) {
            u.send(this, "build", &[])?;
            if !asked.missing() {
                u.send(
                    this,
                    "askMove",
                    &[
                        Number(f64::from(u.int(u.at(asked, Number(1.0))?))),
                        Number(f64::from(u.int(u.at(asked, Number(2.0))?))),
                        Number(f64::from(u.int(u.at(asked, Number(3.0))?))),
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn ask_move_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("SrpExe")?,
            "call",
            &[
                u.text("srp_move_hold"),
                u.add(&[u.get(outer, "action")?, u.text(" "), u.get(outer, "code")?]),
            ],
        )?;
        Ok(Undefined)
    }

    fn ask_move(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("action", Number(f64::from(u.int(Value::arg(args, 0))))),
            ("code", Number(f64::from(u.int(Value::arg(args, 1))))),
        ]);
        let other = Number(f64::from(u.int(Value::arg(args, 2))));

        let mut row: Value;
        let mut label = u.text("");
        {
            let iteration_values = u.send(this, "shownRows", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if u.equals(u.get(row, "action_id")?, other) {
                    label = u.coerce(
                        u.send(u.class("SrpKeysWindow")?, "label", &[row])?,
                        Kind::String,
                    );
                }
            }
        }
        u.set(u.get(this, "stage")?, "focus", Null)?;
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[
                u.text("apply"),
                u.record(&[
                    (
                        "text",
                        u.send(
                            u.get(this, "moveQuestion")?,
                            "replace",
                            &[u.text("%s"), label],
                        )?,
                    ),
                    (
                        "label_ok",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("button_ok")],
                        )?,
                    ),
                    (
                        "label_cancel",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("button_cancel")],
                        )?,
                    ),
                    ("onYes", u.bind(scope, ask_move_callback)),
                ]),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn set_hold_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slider = Value::arg(args, 0);
        u.set(this, "holdSlider", slider)?;
        u.send(u.get(this, "panel")?, "addChild", &[slider])?;
        Ok(Undefined)
    }

    fn get_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "visible")?)))
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "open")?)) {
            return Ok(Flag(false));
        }
        u.set(this, "visible", Flag(false))?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onResize")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "CANCEL")?,
                u.get(this, "onWaitEnd")?,
                Flag(true),
            ],
        )?;
        u.set(this, "awaited", Null)?;
        u.send(this, "endHoldWait", &[])?;
        u.send(this, "clear", &[])?;
        Ok(Flag(true))
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "button")?, "visible", {
            let test = Flag(u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(u.class("SrpKeysWindow")?, "KEYS_FRAME")?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "title")?, u.text("")))
            }
        })?;
        u.set(u.get(this, "button")?, "alpha", Number(1.0))?;
        Ok(Undefined)
    }

    fn on_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.get(this, "keys")?.missing()) || (u.get(this, "stage")?.missing()) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "parent")?,
            "setChildIndex",
            &[
                this,
                Number((u.number(u.path(this, &["parent", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.set(this, "visible", Flag(true))?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onResize")?,
            ],
        )?;
        u.send(this, "build", &[])?;
        u.send(u.class("SrpExe")?, "call", &[u.text("srp_keys"), Null])?;
        Ok(Undefined)
    }

    fn on_close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn on_backdrop(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(u.get(event, "target")?, u.get(this, "backdrop")?) {
            u.send(this, "close", &[])?;
        }
        Ok(Undefined)
    }

    fn on_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "build", &[])?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.class("SrpKeysWindow")?, "empty", &[u.get(this, "body")?])?;
        u.send(u.path(this, &["body", "graphics"])?, "clear", &[])?;
        u.send(u.class("SrpKeysWindow")?, "empty", &[u.get(this, "chips")?])?;
        u.set(this, "keyViews", u.list(&[]))?;
        u.set(this, "rowViews", u.list(&[]))?;
        Ok(Undefined)
    }

    fn empty(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let container = Value::arg(args, 0);

        while u.compare(
            u.get(container, "numChildren")?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(
                container,
                "removeChildAt",
                &[Number((u.number(u.get(container, "numChildren")?)) - (1.0))],
            )?;
        }
        Ok(Undefined)
    }

    fn shown_rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let out = u.list(&[]);
        {
            let iteration_values = u.get(this, "keys")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if (!u.equals(u.get(row, "group_id")?, Number(1.0)))
                    && (!u.equals(u.get(row, "group_id")?, Number(0.0)))
                {
                    u.send(out, "push", &[row])?;
                }
            }
        }
        Ok(out)
    }

    fn sections_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let s = Value::arg(args, 0);
        Ok(Flag(u.compare(
            u.path(s, &["rows", "length"])?,
            Number(0.0),
            Comparison::Greater,
        )))
    }

    fn sections(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);

        let mut row: Value;
        let mut rows: Value;
        let out = u.list(&[]);
        let mut k = Number(0.0);
        while u.compare(
            k,
            u.path(u.class("SrpKeysWindow")?, &["KINDS", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                out,
                "push",
                &[u.record(&[
                    (
                        "heading",
                        if u.compare(k, u.path(this, &["kindNames", "length"])?, Comparison::Less) {
                            u.at(u.get(this, "kindNames")?, k)?
                        } else {
                            u.text("")
                        },
                    ),
                    ("kind", k),
                    ("rows", u.list(&[])),
                ])],
            )?;
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        let other = u.record(&[
            (
                "heading",
                u.send(
                    u.class("survarium.menu.Settings")?,
                    "get_label",
                    &[u.text("s_game")],
                )?,
            ),
            ("kind", Number(-1.0)),
            ("rows", u.list(&[])),
        ]);
        {
            let iteration_values = u.send(this, "shownRows", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                k = Number(f64::from(u.int(u.send(
                    u.class("SrpKeysWindow")?,
                    "kindOf",
                    &[u.get(row, "action_id")?],
                )?)));
                rows = if u.equals(k, Number(-1.0)) {
                    u.get(other, "rows")?
                } else {
                    u.get(u.at(out, k)?, "rows")?
                };
                u.send(rows, "push", &[row])?;
                if !u.equals(
                    u.send(
                        u.get(this, "holdActions")?,
                        "indexOf",
                        &[u.get(row, "action_id")?],
                    )?,
                    Number(-1.0),
                ) {
                    u.send(rows, "push", &[u.send(this, "holdRow", &[row])?])?;
                }
            }
        }
        u.send(out, "push", &[other])?;
        u.send(out, "filter", &[u.bind(scope, sections_callback)])
    }

    fn hold_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);

        let key = u.at(
            u.get(this, "binder")?,
            u.at(u.get(this, "holdKeys")?, u.get(row, "action_id")?)?,
        )?;
        Ok(u.record(&[
            ("hold", Flag(true)),
            ("action_id", u.get(row, "action_id")?),
            ("label", u.get(this, "holdMark")?),
            (
                "key",
                if !key.missing() {
                    u.string(u.get(key, "text")?)
                } else {
                    u.text("")
                },
            ),
            ("group_id", u.get(row, "group_id")?),
            ("type", u.get(row, "type")?),
        ]))
    }

    fn holds_by_key(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let mut name: Value;
        let out = u.record(&[]);
        {
            let iteration_values = u.send(this, "shownRows", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                name = u.coerce(
                    u.at(u.get(this, "holdKeys")?, u.get(row, "action_id")?)?,
                    Kind::String,
                );
                if (!name.missing()) && (!u.equals(name, u.text(""))) {
                    u.send(
                        u.put(out, name, {
                            let test = u.at(out, name)?;
                            if u.truth(test) { test } else { u.list(&[]) }
                        })?,
                        "push",
                        &[row],
                    )?;
                }
            }
        }
        Ok(out)
    }

    fn can_hold(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let rows = Value::arg(args, 1);

        let mut row: Value;
        let key = u.at(u.get(this, "binder")?, name)?;
        if ((key.missing()) || (u.compare(u.get(key, "code")?, Number(1.0), Comparison::LessEqual)))
            || (u.compare(u.get(key, "code")?, Number(255.0), Comparison::Greater))
        {
            return Ok(Flag(false));
        }
        {
            let iteration_values = {
                let test = rows;
                if u.truth(test) { test } else { u.list(&[]) }
            };
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if !(u.truth(u.at(u.get(this, "tapActions")?, u.get(row, "action_id")?)?)) {
                    return Ok(Flag(false));
                }
            }
        }
        Ok(Flag(true))
    }

    fn held_by(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);

        if (u.truth(u.get(row, "hold")?))
            || ((!u.get(row, "key")?.missing()) && (!u.equals(u.get(row, "key")?, u.text(""))))
        {
            return Ok(u.text(""));
        }
        let key = u.at(
            u.get(this, "binder")?,
            u.at(u.get(this, "holdKeys")?, u.get(row, "action_id")?)?,
        )?;
        if key.missing() {
            return Ok(u.text(""));
        }
        Ok(u.coerce(
            if !u.equals(u.get(this, "keyHold")?, u.text("")) {
                u.send(
                    u.get(this, "keyHold")?,
                    "replace",
                    &[u.text("%s"), u.string(u.get(key, "text")?)],
                )?
            } else {
                u.add(&[
                    u.string(u.get(key, "text")?),
                    u.text(" "),
                    u.get(this, "holdMark")?,
                ])
            },
            Kind::String,
        ))
    }

    fn flow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let sections = Value::arg(args, 0);
        let tall = Number(u.number(Value::arg(args, 1)));

        let mut section: Value;
        let mut rows: Value;
        let mut whole: Value;
        let mut split: Value;
        let mut run: Value;
        let mut i: Value;
        let columns = u.list(&[u.list(&[])]);
        let mut y = Number(0.0);
        {
            let iteration_values = sections;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                section = u.at(iteration_values, key_of)?;
                rows = u.get(section, "rows")?;
                whole = Number(u.number(u.plus(
                    u.get(this, "LIST_HEADING")?,
                    Number(
                        (u.number(u.get(rows, "length")?)) * (u.number(u.get(this, "LIST_ROW")?)),
                    ),
                )));
                split = Flag(u.compare(whole, tall, Comparison::Greater));
                if (u.compare(y, Number(0.0), Comparison::Greater))
                    && (u.compare(
                        u.plus(
                            y,
                            if u.truth(split) {
                                u.plus(
                                    u.get(this, "LIST_HEADING")?,
                                    Number(
                                        (u.number(u.send(
                                            u.class("Math")?,
                                            "min",
                                            &[Number(2.0), u.get(rows, "length")?],
                                        )?)) * (u.number(u.get(this, "LIST_ROW")?)),
                                    ),
                                )
                            } else {
                                whole
                            },
                        ),
                        tall,
                        Comparison::Greater,
                    ))
                {
                    u.send(columns, "push", &[u.list(&[])])?;
                    y = Number(0.0);
                }
                u.send(
                    u.at(
                        columns,
                        Number((u.number(u.get(columns, "length")?)) - (1.0)),
                    )?,
                    "push",
                    &[u.record(&[("section", section), ("top", y)])],
                )?;
                y = Number(u.number(u.plus(y, u.get(this, "LIST_HEADING")?)));
                run = Null;
                i = Number(0.0);
                while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
                    u.iteration()?;
                    if (u.compare(
                        u.plus(y, u.get(this, "LIST_ROW")?),
                        tall,
                        Comparison::Greater,
                    )) && (u.compare(y, Number(0.0), Comparison::Greater))
                    {
                        u.send(columns, "push", &[u.list(&[])])?;
                        y = Number(0.0);
                        run = Null;
                    }
                    if run.missing() {
                        run = u.record(&[("section", section), ("top", y), ("rows", u.list(&[]))]);
                        u.send(
                            u.at(
                                columns,
                                Number((u.number(u.get(columns, "length")?)) - (1.0)),
                            )?,
                            "push",
                            &[run],
                        )?;
                    }
                    u.send(u.get(run, "rows")?, "push", &[u.at(rows, i)?])?;
                    y = Number(u.number(u.plus(y, u.get(this, "LIST_ROW")?)));
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
                y = Number(
                    u.number(u.plus(y, Number((u.number(u.get(this, "LIST_ROW")?)) / (2.0)))),
                );
            }
        }
        Ok(columns)
    }

    fn column_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let column = Value::arg(args, 0);

        let last = u.at(column, Number((u.number(u.get(column, "length")?)) - (1.0)))?;
        Ok(Number(u.number(u.plus(
            u.get(last, "top")?,
            if !u.get(last, "rows")?.missing() {
                Number(
                    (u.number(u.path(last, &["rows", "length"])?))
                        * (u.number(u.get(this, "LIST_ROW")?)),
                )
            } else {
                u.get(this, "LIST_HEADING")?
            },
        ))))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let mut shown: Value;
        let mut hold: Value;

        let mut column: Value;

        let line: Value;

        u.send(this, "clear", &[])?;
        let from = u.send(
            u.get(this, "parent")?,
            "globalToLocal",
            &[u.construct(u.class("Point")?, &[Number(0.0), Number(0.0)])?],
        )?;
        let to = u.send(
            u.get(this, "parent")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[
                    u.path(this, &["stage", "stageWidth"])?,
                    u.path(this, &["stage", "stageHeight"])?,
                ],
            )?],
        )?;
        let screen_width = Number((u.number(u.get(to, "x")?)) - (u.number(u.get(from, "x")?)));
        let screen_height = Number((u.number(u.get(to, "y")?)) - (u.number(u.get(from, "y")?)));
        let g = u.path(this, &["backdrop", "graphics"])?;
        u.send(g, "clear", &[])?;
        u.send(g, "beginFill", &[Number(0.0), Number(0.6)])?;
        u.send(
            g,
            "drawRect",
            &[
                u.get(from, "x")?,
                u.get(from, "y")?,
                screen_width,
                screen_height,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        let parts = u.send(this, "sections", &[])?;
        let room_width = Number(
            ((((u.number(screen_width))
                - ((2.0) * (u.number(u.get(u.class("SrpKeysWindow")?, "MARGIN")?))))
                - (u.number(u.get(u.class("SrpKeysWindow")?, "FRAME_LEFT")?)))
                - (u.number(u.get(u.class("SrpKeysWindow")?, "FRAME_RIGHT")?)))
                - ((2.0) * (u.number(u.get(u.class("SrpKeysWindow")?, "SIDE")?))),
        );
        let room_height = Number(
            (u.number(screen_height))
                - ((2.0) * (u.number(u.get(u.class("SrpKeysWindow")?, "MARGIN")?))),
        );
        let hold_bounds = if (!u.get(this, "holdSlider")?.missing())
            && (u.truth(u.path(this, &["holdSlider", "visible"])?))
        {
            u.send(
                u.get(this, "holdSlider")?,
                "getBounds",
                &[u.get(this, "holdSlider")?],
            )?
        } else {
            Null
        };
        let hold_row = Number(u.number(if !hold_bounds.missing() {
            u.add(&[
                u.send(u.class("Math")?, "ceil", &[u.get(hold_bounds, "height")?])?,
                u.get(u.class("SrpKeysWindow")?, "SPACE")?,
                u.get(u.class("SrpKeysWindow")?, "SPACE")?,
            ])
        } else {
            Number(0.0)
        }));
        let fixed = Number(u.number(u.add(&[
            u.get(u.class("SrpKeysWindow")?, "FRAME_TOP")?,
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
            u.get(u.class("SrpKeysWindow")?, "CHIP_HEIGHT")?,
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
            hold_row,
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
            u.get(u.class("SrpKeysWindow")?, "FRAME_BOTTOM")?,
        ])));
        let width = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[room_width, u.get(u.class("SrpKeysWindow")?, "MAX_WIDTH")?],
        )?));
        u.set(this, "keyBox", u.get(u.class("SrpKeysWindow")?, "KEY_BOX")?)?;
        let probe = u.send(
            this,
            "text",
            &[
                u.get(u.class("SrpKeysWindow")?, "KEY_FONT")?,
                Number(16777215.0),
                Flag(true),
            ],
        )?;
        {
            let iteration_values = u.get(this, "binder")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.at(iteration_values, key_of)?;
                u.set(probe, "text", u.string(u.get(key, "text")?))?;
                u.set(
                    this,
                    "keyBox",
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            u.get(this, "keyBox")?,
                            u.plus(
                                u.send(u.class("Math")?, "ceil", &[u.get(probe, "textWidth")?])?,
                                Number(12.0),
                            ),
                        ],
                    )?,
                )?;
            }
        }
        {
            let iteration_values = u.send(this, "shownRows", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                shown = u.at(iteration_values, key_of)?;
                hold = u.coerce(u.send(this, "heldBy", &[shown])?, Kind::String);
                if !u.equals(hold, u.text("")) {
                    u.set(probe, "text", hold)?;
                    u.set(
                        this,
                        "keyBox",
                        u.send(
                            u.class("Math")?,
                            "max",
                            &[
                                u.get(this, "keyBox")?,
                                u.plus(
                                    u.send(
                                        u.class("Math")?,
                                        "ceil",
                                        &[u.get(probe, "textWidth")?],
                                    )?,
                                    Number(12.0),
                                ),
                            ],
                        )?,
                    )?;
                }
            }
        }
        let columns = u.send(
            u.class("SrpKeysWindow")?,
            "listColumns",
            &[
                parts,
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(1.0),
                        u.send(
                            u.class("Math")?,
                            "floor",
                            &[Number(
                                (u.number(
                                    u.plus(width, u.get(u.class("SrpKeysWindow")?, "LIST_GAP")?),
                                )) / (u.number(u.plus(
                                    Number(
                                        (u.number(u.plus(
                                            u.get(u.class("SrpKeysWindow")?, "LIST_COLUMN")?,
                                            u.get(this, "keyBox")?,
                                        )))
                                            - (u.number(
                                                u.get(u.class("SrpKeysWindow")?, "KEY_BOX")?,
                                            )),
                                    ),
                                    u.get(u.class("SrpKeysWindow")?, "LIST_GAP")?,
                                ))),
                            )],
                        )?,
                    ],
                )?,
            ],
        )?;
        let mut tallest = Number(0.0);
        {
            let iteration_values = columns;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                column = u.at(iteration_values, key_of)?;
                tallest = Number(u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        tallest,
                        u.send(u.class("SrpKeysWindow")?, "columnHeight", &[column])?,
                    ],
                )?));
            }
        }
        u.set(
            this,
            "unit",
            u.send(
                u.class("Math")?,
                "floor",
                &[u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        u.get(u.class("SrpKeysWindow")?, "MAX_UNIT")?,
                        Number(
                            (u.number(width))
                                / (u.number(u.add(&[
                                    u.get(u.class("SrpKeysWindow")?, "DESK_UNITS")?,
                                    u.get(u.class("SrpKeysWindow")?, "MOUSE_GAP")?,
                                    u.get(u.class("SrpKeysWindow")?, "MOUSE_UNITS")?,
                                ]))),
                        ),
                        Number(
                            (((u.number(room_height)) - (u.number(fixed))) - (u.number(tallest)))
                                / (u.number(u.get(u.class("SrpKeysWindow")?, "DESK_ROWS")?)),
                        ),
                    ],
                )?],
            )?,
        )?;
        u.set(
            this,
            "unit",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.get(u.class("SrpKeysWindow")?, "MIN_UNIT")?,
                    u.get(this, "unit")?,
                ],
            )?,
        )?;
        let w = Number(u.number(u.add(&[
            u.get(u.class("SrpKeysWindow")?, "FRAME_LEFT")?,
            u.get(u.class("SrpKeysWindow")?, "FRAME_RIGHT")?,
            Number((2.0) * (u.number(u.get(u.class("SrpKeysWindow")?, "SIDE")?))),
            width,
        ])));
        let desk_top = Number(u.number(u.plus(
            u.get(u.class("SrpKeysWindow")?, "FRAME_TOP")?,
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
        )));
        let chips_top = Number(u.number(u.add(&[
            desk_top,
            Number(
                (u.number(u.get(this, "unit")?))
                    * (u.number(u.get(u.class("SrpKeysWindow")?, "DESK_ROWS")?)),
            ),
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
        ])));
        let hold_top = Number(u.number(u.add(&[
            chips_top,
            u.get(u.class("SrpKeysWindow")?, "CHIP_HEIGHT")?,
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
        ])));
        let list_top = Number(u.number(u.plus(hold_top, hold_row)));
        let h = Number(u.number(u.add(&[
            list_top,
            tallest,
            u.get(u.class("SrpKeysWindow")?, "SPACE")?,
            u.get(u.class("SrpKeysWindow")?, "FRAME_BOTTOM")?,
        ])));
        let left = Number(u.number(u.plus(
            u.get(u.class("SrpKeysWindow")?, "FRAME_LEFT")?,
            u.get(u.class("SrpKeysWindow")?, "SIDE")?,
        )));
        let desk_width = Number(
            (u.number(u.get(this, "unit")?))
                * (u.number(u.add(&[
                    u.get(u.class("SrpKeysWindow")?, "DESK_UNITS")?,
                    u.get(u.class("SrpKeysWindow")?, "MOUSE_GAP")?,
                    u.get(u.class("SrpKeysWindow")?, "MOUSE_UNITS")?,
                ]))),
        );
        let desk_left = Number(u.number(u.plus(
            left,
            u.send(
                u.class("Math")?,
                "round",
                &[Number(((u.number(width)) - (u.number(desk_width))) / (2.0))],
            )?,
        )));
        u.send(
            this,
            "drawMouse",
            &[
                u.plus(
                    desk_left,
                    Number(
                        (u.number(u.get(this, "unit")?))
                            * (u.number(u.plus(
                                u.get(u.class("SrpKeysWindow")?, "DESK_UNITS")?,
                                u.get(u.class("SrpKeysWindow")?, "MOUSE_GAP")?,
                            ))),
                    ),
                ),
                desk_top,
            ],
        )?;
        u.send(
            this,
            "drawCaps",
            &[u.send(this, "capsOf", &[desk_left, desk_top])?],
        )?;
        u.send(this, "legend", &[left, chips_top, width])?;
        if !hold_bounds.missing() {
            u.set(
                u.get(this, "holdSlider")?,
                "x",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (u.number(left))
                            - (u.number(u.path(this, &["holdSlider", "textField", "x"])?)),
                    )],
                )?,
            )?;
            u.set(
                u.get(this, "holdSlider")?,
                "y",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (u.number(hold_top)) - (u.number(u.get(hold_bounds, "top")?)),
                    )],
                )?,
            )?;
            u.send(
                u.get(this, "panel")?,
                "setChildIndex",
                &[
                    u.get(this, "holdSlider")?,
                    Number((u.number(u.path(this, &["panel", "numChildren"])?)) - (1.0)),
                ],
            )?;
            line = u.path(this, &["body", "graphics"])?;
            u.send(line, "beginFill", &[Number(16777215.0), Number(0.07)])?;
            u.send(
                line,
                "drawRect",
                &[
                    left,
                    Number(
                        (u.number(list_top))
                            - (u.number(u.get(u.class("SrpKeysWindow")?, "SPACE")?)),
                    ),
                    width,
                    Number(1.0),
                ],
            )?;
            u.send(line, "endFill", &[])?;
        }
        u.set(this, "keyUses", u.send(this, "usesOf", &[])?)?;
        u.send(this, "drawLists", &[columns, left, list_top, width])?;
        u.send(this, "drawFrame", &[w, h])?;
        u.set(u.get(this, "titleField")?, "text", u.get(this, "title")?)?;
        u.set(
            u.get(this, "titleField")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    ((u.number(w)) - (u.number(u.path(this, &["titleField", "width"])?))) / (2.0),
                )],
            )?,
        )?;
        u.set(
            u.get(this, "titleField")?,
            "y",
            u.get(u.class("SrpKeysWindow")?, "TITLE_Y")?,
        )?;
        u.set(
            u.get(this, "closeButton")?,
            "x",
            Number((u.number(w)) - (u.number(u.get(u.class("SrpKeysWindow")?, "CLOSE_RIGHT")?))),
        )?;
        u.set(
            u.get(this, "closeButton")?,
            "y",
            u.get(u.class("SrpKeysWindow")?, "TITLE_Y")?,
        )?;
        let scale = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(1.0),
                Number(
                    ((u.number(screen_width))
                        - ((2.0) * (u.number(u.get(u.class("SrpKeysWindow")?, "MARGIN")?))))
                        / (u.number(w)),
                ),
                Number(
                    ((u.number(screen_height))
                        - ((2.0) * (u.number(u.get(u.class("SrpKeysWindow")?, "MARGIN")?))))
                        / (u.number(h)),
                ),
            ],
        )?));
        u.set(
            u.get(this, "panel")?,
            "scaleX",
            u.set(u.get(this, "panel")?, "scaleY", scale)?,
        )?;
        u.set(
            u.get(this, "panel")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    u.get(from, "x")?,
                    Number(
                        ((u.number(screen_width)) - ((u.number(w)) * (u.number(scale)))) / (2.0),
                    ),
                )],
            )?,
        )?;
        u.set(
            u.get(this, "panel")?,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    u.get(from, "y")?,
                    Number(
                        ((u.number(screen_height)) - ((u.number(h)) * (u.number(scale)))) / (2.0),
                    ),
                )],
            )?,
        )?;
        Ok(Undefined)
    }

    fn list_columns(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let parts = Value::arg(args, 0);
        let count = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut section: Value;

        let mut columns: Value;
        let mut total = Number(0.0);
        {
            let iteration_values = parts;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                section = u.at(iteration_values, key_of)?;
                total = Number(u.number(u.plus(
                    total,
                    u.add(&[
                        u.get(this, "LIST_HEADING")?,
                        Number(
                            (u.number(u.path(section, &["rows", "length"])?))
                                * (u.number(u.get(this, "LIST_ROW")?)),
                        ),
                        Number((u.number(u.get(this, "LIST_ROW")?)) / (2.0)),
                    ]),
                )));
            }
        }
        let mut tall = Number(
            (u.number(u.send(
                u.class("Math")?,
                "ceil",
                &[Number(
                    ((u.number(total)) / (u.number(count))) / (u.number(u.get(this, "LIST_ROW")?)),
                )],
            )?)) * (u.number(u.get(this, "LIST_ROW")?)),
        );
        loop {
            u.iteration()?;
            columns = u.send(this, "flow", &[parts, tall])?;
            if u.compare(u.get(columns, "length")?, count, Comparison::LessEqual) {
                return Ok(columns);
            }
            tall = Number(u.number(u.plus(tall, u.get(this, "LIST_ROW")?)));
        }
    }

    fn key_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);

        let mut each: Value;
        let name = u.coerce(
            u.at(u.get(this, "rowKeys")?, u.get(row, "action_id")?)?,
            Kind::String,
        );
        if ((!name.missing()) && (!u.at(u.get(this, "binder")?, name)?.missing()))
            && (u.equals(
                u.get(u.at(u.get(this, "binder")?, name)?, "text")?,
                u.get(row, "key")?,
            ))
        {
            return Ok(u.coerce(name, Kind::String));
        }
        if (u.get(row, "key")?.missing()) || (u.equals(u.get(row, "key")?, u.text(""))) {
            return Ok(u.text(""));
        }
        {
            let iteration_values = u.get(this, "binder")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                each = u.coerce(key_of, Kind::String);
                if u.equals(
                    u.get(u.at(u.get(this, "binder")?, each)?, "text")?,
                    u.get(row, "key")?,
                ) {
                    return Ok(u.coerce(each, Kind::String));
                }
            }
        }
        Ok(u.text(""))
    }

    fn rows_by_key(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let mut name: Value;
        let out = u.record(&[]);
        {
            let iteration_values = u.send(this, "shownRows", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                name = u.coerce(u.send(this, "keyName", &[row])?, Kind::String);
                if !u.equals(name, u.text("")) {
                    u.send(
                        u.put(out, name, {
                            let test = u.at(out, name)?;
                            if u.truth(test) { test } else { u.list(&[]) }
                        })?,
                        "push",
                        &[row],
                    )?;
                }
            }
        }
        Ok(out)
    }

    fn caps_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));

        let mut key: Value;

        let mut part: Value;

        let mut name: Value;

        let bound = u.send(this, "rowsByKey", &[])?;
        let held = u.send(this, "holdsByKey", &[])?;
        let drawn = u.record(&[]);
        let out = u.list(&[]);
        {
            let iteration_values = u.get(u.class("SrpKeysWindow")?, "KEYBOARD")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.at(iteration_values, key_of)?;
                u.put(drawn, u.at(key, Number(0.0))?, Flag(true))?;
                u.send(
                    out,
                    "push",
                    &[u.list(&[
                        u.at(key, Number(0.0))?,
                        u.plus(
                            x,
                            Number(
                                (u.number(u.at(key, Number(1.0))?))
                                    * (u.number(u.get(this, "unit")?)),
                            ),
                        ),
                        u.plus(
                            y,
                            Number(
                                (u.number(u.at(key, Number(2.0))?))
                                    * (u.number(u.get(this, "unit")?)),
                            ),
                        ),
                        Number(
                            (u.number(u.at(key, Number(3.0))?)) * (u.number(u.get(this, "unit")?)),
                        ),
                        u.get(this, "unit")?,
                        u.at(bound, u.at(key, Number(0.0))?)?,
                        u.at(held, u.at(key, Number(0.0))?)?,
                    ])],
                )?;
            }
        }
        let mouse_x = Number(u.number(u.plus(
            x,
            Number(
                (u.number(u.get(this, "unit")?))
                    * (u.number(u.plus(
                        u.get(u.class("SrpKeysWindow")?, "DESK_UNITS")?,
                        u.get(u.class("SrpKeysWindow")?, "MOUSE_GAP")?,
                    ))),
            ),
        )));
        {
            let iteration_values = u.get(u.class("SrpKeysWindow")?, "MOUSE")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                part = u.at(iteration_values, key_of)?;
                u.put(drawn, u.at(part, Number(0.0))?, Flag(true))?;
                u.send(
                    out,
                    "push",
                    &[u.list(&[
                        u.at(part, Number(0.0))?,
                        u.plus(
                            mouse_x,
                            Number(
                                (u.number(u.at(part, Number(1.0))?))
                                    * (u.number(u.get(this, "unit")?)),
                            ),
                        ),
                        u.plus(
                            y,
                            Number(
                                (u.number(u.at(part, Number(2.0))?))
                                    * (u.number(u.get(this, "unit")?)),
                            ),
                        ),
                        Number(
                            (u.number(u.at(part, Number(3.0))?)) * (u.number(u.get(this, "unit")?)),
                        ),
                        Number(
                            (u.number(u.at(part, Number(4.0))?)) * (u.number(u.get(this, "unit")?)),
                        ),
                        u.at(bound, u.at(part, Number(0.0))?)?,
                        u.at(held, u.at(part, Number(0.0))?)?,
                    ])],
                )?;
            }
        }
        let others = u.list(&[]);
        {
            let iteration_values = bound;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(key_of, Kind::String);
                u.send(others, "push", &[name])?;
            }
        }
        {
            let iteration_values = held;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(key_of, Kind::String);
                if u.equals(u.send(others, "indexOf", &[name])?, Number(-1.0)) {
                    u.send(others, "push", &[name])?;
                }
            }
        }
        let mut n = Number(0.0);
        {
            let iteration_values = others;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if !(u.truth(u.at(drawn, name)?)) {
                    u.send(
                        out,
                        "push",
                        &[u.list(&[
                            name,
                            u.plus(
                                mouse_x,
                                Number(((u.number(n)) % (3.0)) * (u.number(u.get(this, "unit")?))),
                            ),
                            u.add(&[
                                y,
                                Number(
                                    (u.number(u.get(this, "unit")?))
                                        * (u.number(u.plus(
                                            u.get(u.class("SrpKeysWindow")?, "MOUSE_HEIGHT")?,
                                            Number(0.35),
                                        ))),
                                ),
                                Number(
                                    (f64::from(u.int(Number((u.number(n)) / (3.0)))))
                                        * (u.number(u.get(this, "unit")?)),
                                ),
                            ]),
                            u.get(this, "unit")?,
                            u.get(this, "unit")?,
                            u.at(bound, name)?,
                            u.at(held, name)?,
                        ])],
                    )?;
                    n = Number(f64::from(u.int(Number((u.number(n)) + 1.0))));
                }
            }
        }
        Ok(out)
    }

    fn draw_caps_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let c = Value::arg(args, 0);
        u.set(
            u.get(outer, "probe")?,
            "defaultTextFormat",
            u.send(
                u.class("SrpKeysWindow")?,
                "sized",
                &[
                    u.path(outer, &["probe", "defaultTextFormat"])?,
                    u.path(outer, &["$this", "legendSize"])?,
                ],
            )?,
        )?;
        u.set(
            u.get(outer, "probe")?,
            "width",
            Number(
                (u.number(u.send(u.get(outer, "$this")?, "inner", &[u.at(c, Number(3.0))?])?))
                    - (6.0),
            ),
        )?;
        u.set(
            u.get(outer, "probe")?,
            "text",
            u.send(u.get(outer, "$this")?, "legendOf", &[u.at(c, Number(0.0))?])?,
        )?;
        Ok(Number(
            ((u.number(u.send(u.get(outer, "$this")?, "inner", &[u.at(c, Number(4.0))?])?))
                - (u.number(u.plus(u.path(outer, &["probe", "textHeight"])?, Number(2.0)))))
                - (4.0),
        ))
    }

    fn draw_caps_callback_2_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let t = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(!u.equals(t, u.text(""))))
    }

    fn draw_caps_callback_2(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", u.get(outer, "$this")?), ("$up", outer)]);
        let c = Value::arg(args, 0);

        let actions = u.coerce(
            u.send(
                u.send(
                    u.list(&[
                        u.send(
                            u.class("SrpKeysWindow")?,
                            "actionsOf",
                            &[u.at(c, Number(5.0))?],
                        )?,
                        u.send(u.get(outer, "$this")?, "holdsOf", &[u.at(c, Number(6.0))?])?,
                    ]),
                    "filter",
                    &[u.bind(scope, draw_caps_callback_2_callback)],
                )?,
                "join",
                &[u.text("\x0a")],
            )?,
            Kind::String,
        );
        if u.equals(actions, u.text("")) {
            return Ok(Flag(true));
        }
        let height = Number(u.number(u.send(outer, "room", &[c])?));
        u.set(
            u.get(outer, "probe")?,
            "defaultTextFormat",
            u.send(
                u.class("SrpKeysWindow")?,
                "sized",
                &[
                    u.path(outer, &["probe", "defaultTextFormat"])?,
                    u.path(outer, &["$this", "actionSize"])?,
                ],
            )?,
        )?;
        u.set(
            u.get(outer, "probe")?,
            "width",
            Number(
                (u.number(u.send(u.get(outer, "$this")?, "inner", &[u.at(c, Number(3.0))?])?))
                    - (6.0),
            ),
        )?;
        u.set(u.get(outer, "probe")?, "text", actions)?;
        Ok(Flag(u.compare(
            u.plus(u.path(outer, &["probe", "textHeight"])?, Number(2.0)),
            height,
            Comparison::LessEqual,
        )))
    }

    fn draw_caps_callback_3(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let c = Value::arg(args, 0);
        Ok(Flag(u.truth(u.send(outer, "fits", &[c])?)))
    }

    fn draw_caps(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("probe", Null),
            ("room", Null),
            ("fits", Null),
        ]);
        let caps = Value::arg(args, 0);
        let mut c: Value;
        u.set(
            this,
            "legendSize",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(9.0),
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number((u.number(u.get(this, "unit")?)) * (0.2))],
                    )?,
                ],
            )?,
        )?;
        u.set(
            scope,
            "probe",
            u.send(
                this,
                "text",
                &[
                    u.get(this, "legendSize")?,
                    u.get(u.class("SrpKeysWindow")?, "INK")?,
                    Flag(true),
                ],
            )?,
        )?;
        u.set(
            u.get(scope, "probe")?,
            "multiline",
            u.set(u.get(scope, "probe")?, "wordWrap", Flag(true))?,
        )?;
        u.set(scope, "room", u.bind(scope, draw_caps_callback))?;
        u.set(scope, "fits", u.bind(scope, draw_caps_callback_2))?;
        u.set(this, "actionSize", u.get(this, "legendSize")?)?;
        while (u.compare(
            u.get(this, "actionSize")?,
            u.get(u.class("SrpKeysWindow")?, "MIN_ACTION_SIZE")?,
            Comparison::Greater,
        )) && (!(u.truth(u.send(caps, "every", &[u.bind(scope, draw_caps_callback_3)])?)))
        {
            u.iteration()?;

            u.set(
                this,
                "actionSize",
                Number((u.number(u.get(this, "actionSize")?)) - 1.0),
            )?;
        }
        {
            let iteration_values = caps;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                c = u.at(iteration_values, key_of)?;
                u.send(
                    this,
                    "cap",
                    &[
                        u.at(c, Number(0.0))?,
                        u.at(c, Number(1.0))?,
                        u.at(c, Number(2.0))?,
                        u.at(c, Number(3.0))?,
                        u.at(c, Number(4.0))?,
                        u.at(c, Number(5.0))?,
                        u.at(c, Number(6.0))?,
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn sized(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let format = Value::arg(args, 0);
        let size = Number(u.number(Value::arg(args, 1)));
        u.set(format, "size", size)?;
        Ok(format)
    }

    fn inner(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(u.number(Value::arg(args, 0)));
        Ok(Number(
            (u.number(size))
                - (u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(3.0),
                        u.send(
                            u.class("Math")?,
                            "round",
                            &[Number((u.number(u.get(this, "unit")?)) * (0.09))],
                        )?,
                    ],
                )?)),
        ))
    }

    fn legend_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);

        let key = u.at(u.get(this, "binder")?, name)?;
        Ok(u.coerce(
            if !key.missing() {
                u.string(u.get(key, "text")?)
            } else {
                u.send(name, "replace", &[u.pattern("^k", "")?, u.text("")])?
            },
            Kind::String,
        ))
    }

    fn actions_of_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let r = Value::arg(args, 0);
        Ok(u.coerce(
            u.send(u.class("SrpKeysWindow")?, "label", &[r])?,
            Kind::String,
        ))
    }

    fn actions_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        let rows = Value::arg(args, 0);
        Ok(u.coerce(
            u.send(
                u.send(
                    {
                        let test = rows;
                        if u.truth(test) { test } else { u.list(&[]) }
                    },
                    "map",
                    &[u.bind(scope, actions_of_callback)],
                )?,
                "join",
                &[u.text(" · ")],
            )?,
            Kind::String,
        ))
    }

    fn holds_of_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let r = Value::arg(args, 0);
        Ok(u.coerce(
            u.add(&[
                u.send(u.class("SrpKeysWindow")?, "label", &[r])?,
                u.text(" "),
                u.path(outer, &["$this", "holdMark"])?,
            ]),
            Kind::String,
        ))
    }

    fn holds_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        let rows = Value::arg(args, 0);
        Ok(u.coerce(
            u.send(
                u.send(
                    {
                        let test = rows;
                        if u.truth(test) { test } else { u.list(&[]) }
                    },
                    "map",
                    &[u.bind(scope, holds_of_callback)],
                )?,
                "join",
                &[u.text(" · ")],
            )?,
            Kind::String,
        ))
    }

    fn draw_mouse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));

        let shell = u.construct(u.class("Shape")?, &[])?;
        let g = u.get(shell, "graphics")?;
        u.send(
            g,
            "lineStyle",
            &[
                Number(1.0),
                u.get(u.class("SrpKeysWindow")?, "BOX_EDGE_FREE")?,
                Number(1.0),
                Flag(true),
            ],
        )?;
        u.send(
            g,
            "beginFill",
            &[u.get(u.class("SrpKeysWindow")?, "BOX_FILL")?, Number(0.85)],
        )?;
        u.send(
            g,
            "drawRoundRect",
            &[
                x,
                y,
                Number(
                    (u.number(u.get(u.class("SrpKeysWindow")?, "MOUSE_UNITS")?))
                        * (u.number(u.get(this, "unit")?)),
                ),
                Number(
                    (u.number(u.get(u.class("SrpKeysWindow")?, "MOUSE_HEIGHT")?))
                        * (u.number(u.get(this, "unit")?)),
                ),
                Number((u.number(u.get(this, "unit")?)) * (2.4)),
                Number((u.number(u.get(this, "unit")?)) * (2.4)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(u.get(this, "body")?, "addChild", &[shell])?;
        Ok(Undefined)
    }

    fn cap_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(outer, "$this")?,
            "paintCap",
            &[u.get(outer, "view")?, Flag(true)],
        )?;
        Ok(Undefined)
    }

    fn cap_callback_2(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(outer, "$this")?,
            "paintCap",
            &[u.get(outer, "view")?, Flag(false)],
        )?;
        Ok(Undefined)
    }

    fn cap_callback_3(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(u.get(outer, "$this")?, "pressKey", &[u.get(outer, "view")?])?;
        Ok(Undefined)
    }

    fn cap(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("view", Null)]);
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let w = Number(u.number(Value::arg(args, 3)));
        let h = Number(u.number(Value::arg(args, 4)));
        let rows = Value::arg(args, 5);
        let holds = Value::arg(args, 6);

        let field: Value;

        let hold_field: Value;

        let mut inside: Value;
        let gap = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(3.0),
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number((u.number(u.get(this, "unit")?)) * (0.09))],
                )?,
            ],
        )?));
        let key = u.at(u.get(this, "binder")?, name)?;
        let live = Flag(u.truth({
            let test = Flag(!key.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(key, "code")?, Number(1.0)))
            }
        }));
        let sprite = u.construct(u.class("Sprite")?, &[])?;
        u.set(
            sprite,
            "name",
            u.add(&[
                u.get(u.class("SrpKeysWindow")?, "NAME")?,
                u.text("_key_"),
                name,
            ]),
        )?;
        u.set(sprite, "x", u.send(u.class("Math")?, "round", &[x])?)?;
        u.set(sprite, "y", u.send(u.class("Math")?, "round", &[y])?)?;
        u.set(sprite, "mouseChildren", Flag(false))?;
        let match_ = {
            let test = rows;
            if u.truth(test) { test } else { u.list(&[]) }
        };
        let first = if u.compare(u.get(match_, "length")?, Number(0.0), Comparison::Greater) {
            u.at(match_, Number(0.0))?
        } else {
            Null
        };
        let kind = Number(f64::from(u.int(if !first.missing() {
            u.send(
                u.class("SrpKeysWindow")?,
                "kindOf",
                &[u.get(first, "action_id")?],
            )?
        } else {
            Number(-1.0)
        })));
        u.set(
            scope,
            "view",
            u.record(&[
                ("name", name),
                ("sprite", sprite),
                (
                    "kinds",
                    u.send(
                        u.send(u.class("SrpKeysWindow")?, "kindsOf", &[rows])?,
                        "concat",
                        &[u.send(u.class("SrpKeysWindow")?, "kindsOf", &[holds])?],
                    )?,
                ),
                ("rows", {
                    let test = rows;
                    if u.truth(test) { test } else { u.list(&[]) }
                }),
                ("holds", {
                    let test = holds;
                    if u.truth(test) { test } else { u.list(&[]) }
                }),
                ("w", Number((u.number(w)) - (u.number(gap)))),
                ("h", Number((u.number(h)) - (u.number(gap)))),
                ("kind", kind),
                ("live", live),
                ("holdRule", Number(0.0)),
            ]),
        )?;
        let legend_field = u.send(
            this,
            "text",
            &[
                u.get(this, "legendSize")?,
                if (!first.missing())
                    || (u.compare(
                        u.path(scope, &["view", "holds", "length"])?,
                        Number(0.0),
                        Comparison::Greater,
                    ))
                {
                    Number(16777215.0)
                } else {
                    Number(9080208.0)
                },
                Flag(true),
            ],
        )?;
        u.set(
            legend_field,
            "multiline",
            u.set(legend_field, "wordWrap", Flag(true))?,
        )?;
        u.set(
            legend_field,
            "width",
            Number((u.number(u.path(scope, &["view", "w"])?)) - (6.0)),
        )?;
        u.set(legend_field, "text", u.send(this, "legendOf", &[name])?)?;
        u.set(legend_field, "x", Number(3.0))?;
        u.set(legend_field, "y", Number(1.0))?;
        u.send(sprite, "addChild", &[legend_field])?;
        let mut top = Number((u.number(u.get(legend_field, "height")?)) - (2.0));
        let actions = u.coerce(
            u.send(u.class("SrpKeysWindow")?, "actionsOf", &[match_])?,
            Kind::String,
        );
        if !u.equals(actions, u.text("")) {
            field = u.send(
                this,
                "text",
                &[
                    u.get(this, "actionSize")?,
                    u.get(u.class("SrpKeysWindow")?, "INK")?,
                    Flag(true),
                ],
            )?;
            u.set(field, "multiline", u.set(field, "wordWrap", Flag(true))?)?;
            u.set(
                field,
                "width",
                Number((u.number(u.path(scope, &["view", "w"])?)) - (6.0)),
            )?;
            u.set(field, "text", actions)?;
            u.set(field, "x", Number(3.0))?;
            u.set(field, "y", top)?;
            u.send(sprite, "addChild", &[field])?;
            top =
                Number(u.number(u.plus(top, Number((u.number(u.get(field, "height")?)) - (2.0)))));
        }
        let held = u.coerce(u.send(this, "holdsOf", &[holds])?, Kind::String);
        if (!u.equals(held, u.text("")))
            && (u.compare(
                u.plus(top, Number(4.0)),
                u.path(scope, &["view", "h"])?,
                Comparison::Less,
            ))
        {
            u.set(u.get(scope, "view")?, "holdRule", u.plus(top, Number(2.0)))?;
            hold_field = u.send(
                this,
                "text",
                &[
                    u.get(this, "actionSize")?,
                    u.get(u.class("SrpKeysWindow")?, "HOLD_INK")?,
                    Flag(true),
                ],
            )?;
            u.set(
                hold_field,
                "multiline",
                u.set(hold_field, "wordWrap", Flag(true))?,
            )?;
            u.set(
                hold_field,
                "width",
                Number((u.number(u.path(scope, &["view", "w"])?)) - (6.0)),
            )?;
            u.set(hold_field, "text", held)?;
            u.set(hold_field, "x", Number(3.0))?;
            u.set(hold_field, "y", u.plus(top, Number(3.0)))?;
            u.send(sprite, "addChild", &[hold_field])?;
        }
        u.send(this, "paintCap", &[u.get(scope, "view")?, Flag(false)])?;
        let mut t = Number(0.0);
        while u.compare(t, u.get(sprite, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            inside = u.cast(u.send(sprite, "getChildAt", &[t])?, u.class("TextField")?);
            if (!inside.missing())
                && (u.compare(
                    u.plus(u.get(inside, "y")?, u.get(inside, "height")?),
                    u.path(scope, &["view", "h"])?,
                    Comparison::Greater,
                ))
            {
                u.set(
                    inside,
                    "autoSize",
                    u.get(u.class("TextFieldAutoSize")?, "NONE")?,
                )?;
                u.set(
                    inside,
                    "y",
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.get(inside, "y")?,
                            Number((u.number(u.path(scope, &["view", "h"])?)) - (4.0)),
                        ],
                    )?,
                )?;
                u.set(
                    inside,
                    "height",
                    Number(
                        (u.number(u.path(scope, &["view", "h"])?))
                            - (u.number(u.get(inside, "y")?)),
                    ),
                )?;
            }
            t = Number(f64::from(u.int(Number((u.number(t)) + 1.0))));
        }
        if u.truth(live) {
            u.send(
                sprite,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.bind(scope, cap_callback),
                ],
            )?;
            u.send(
                sprite,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.bind(scope, cap_callback_2),
                ],
            )?;
            u.send(
                sprite,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.bind(scope, cap_callback_3),
                ],
            )?;
            if (!u.equals(u.get(this, "awaitedHold")?, Number(-1.0)))
                && (!(u.truth(u.send(this, "canHold", &[name, rows])?)))
            {
                u.set(sprite, "alpha", u.get(u.class("SrpKeysWindow")?, "FADED")?)?;
            }
        } else {
            u.set(sprite, "alpha", Number(0.45))?;
        }
        u.send(u.get(this, "body")?, "addChild", &[sprite])?;
        u.send(u.get(this, "keyViews")?, "push", &[u.get(scope, "view")?])?;
        Ok(Undefined)
    }

    fn paint_cap(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let view = Value::arg(args, 0);
        let over = Flag(u.truth(Value::arg(args, 1)));

        let colour: Value;
        let mut dash: Value;
        let g = u.path(view, &["sprite", "graphics"])?;
        u.send(g, "clear", &[])?;
        let waiting = Flag(u.truth({
            let test = Flag(!u.get(this, "awaited")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.send(u.get(view, "rows")?, "indexOf", &[u.get(this, "awaited")?])?,
                    Number(-1.0),
                ))
            }
        }));
        let bound = Flag(u.truth({
            let test = {
                let test = Flag(!u.equals(u.get(view, "kind")?, Number(-1.0)));
                if u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.path(view, &["rows", "length"])?,
                        Number(0.0),
                        Comparison::Greater,
                    ))
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.path(view, &["holds", "length"])?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            }
        }));
        let edge = Number(f64::from(u.int(
            if u.equals(u.get(view, "name")?, u.get(this, "refusedKey")?) {
                u.get(u.class("SrpKeysWindow")?, "REFUSED")?
            } else {
                if u.truth(waiting) {
                    u.get(u.class("SrpKeysWindow")?, "AWAITED")?
                } else {
                    if u.truth(over) {
                        Number(16777215.0)
                    } else {
                        if u.truth(bound) {
                            u.get(u.class("SrpKeysWindow")?, "BOX_EDGE")?
                        } else {
                            u.get(u.class("SrpKeysWindow")?, "BOX_EDGE_FREE")?
                        }
                    }
                }
            },
        ) as u32));
        u.send(
            g,
            "lineStyle",
            &[Number(1.0), edge, Number(1.0), Flag(true)],
        )?;
        u.send(
            g,
            "beginFill",
            &[
                if u.truth(over) {
                    Number(1842721.0)
                } else {
                    u.get(u.class("SrpKeysWindow")?, "BOX_FILL")?
                },
                Number(0.88),
            ],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.5),
                Number(0.5),
                Number((u.number(u.get(view, "w")?)) - (1.0)),
                Number((u.number(u.get(view, "h")?)) - (1.0)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(g, "lineStyle", &[])?;
        if !u.equals(u.get(view, "kind")?, Number(-1.0)) {
            colour = Number(f64::from(u.int(u.get(
                u.at(
                    u.get(u.class("SrpKeysWindow")?, "KINDS")?,
                    u.get(view, "kind")?,
                )?,
                "colour",
            )?) as u32));
            u.send(g, "beginFill", &[colour, Number(0.13)])?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(1.0),
                    Number(1.0),
                    Number((u.number(u.get(view, "w")?)) - (2.0)),
                    Number((u.number(u.get(view, "h")?)) - (2.0)),
                ],
            )?;
            u.send(g, "endFill", &[])?;
            u.send(g, "beginFill", &[colour, Number(0.95)])?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(1.0),
                    Number((u.number(u.get(view, "h")?)) - (4.0)),
                    Number((u.number(u.get(view, "w")?)) - (2.0)),
                    Number(3.0),
                ],
            )?;
            u.send(g, "endFill", &[])?;
        }
        if u.compare(u.get(view, "holdRule")?, Number(0.0), Comparison::Greater) {
            u.send(
                g,
                "beginFill",
                &[u.get(u.class("SrpKeysWindow")?, "HOLD_INK")?, Number(0.8)],
            )?;
            dash = Number(3.0);
            while u.compare(
                u.plus(dash, Number(3.0)),
                Number((u.number(u.get(view, "w")?)) - (3.0)),
                Comparison::LessEqual,
            ) {
                u.iteration()?;
                u.send(
                    g,
                    "drawRect",
                    &[dash, u.get(view, "holdRule")?, Number(3.0), Number(1.0)],
                )?;
                dash = Number(u.number(u.plus(dash, Number(6.0))));
            }
            u.send(g, "endFill", &[])?;
        }
        Ok(Undefined)
    }

    fn kinds_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        let mut row: Value;
        let out = u.list(&[]);
        {
            let iteration_values = {
                let test = rows;
                if u.truth(test) { test } else { u.list(&[]) }
            };
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                u.send(
                    out,
                    "push",
                    &[u.send(this, "kindOf", &[u.get(row, "action_id")?])?],
                )?;
            }
        }
        Ok(out)
    }

    fn label(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        Ok(u.coerce(
            u.send(
                u.string(u.get(row, "label")?),
                "replace",
                &[u.pattern("\\s+$", "")?, u.text("")],
            )?,
            Kind::String,
        ))
    }

    fn legend(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        let width = Number(u.number(Value::arg(args, 2)));

        let mut chip: Value;
        let mut field: Value;
        let mut g: Value;

        let mut at = Number(0.0);
        let mut k = Number(0.0);
        while (u.compare(
            k,
            u.path(u.class("SrpKeysWindow")?, &["KINDS", "length"])?,
            Comparison::Less,
        )) && (u.compare(k, u.path(this, &["kindNames", "length"])?, Comparison::Less))
        {
            u.iteration()?;
            chip = u.construct(u.class("Sprite")?, &[])?;
            u.set(
                chip,
                "name",
                u.add(&[
                    u.get(u.class("SrpKeysWindow")?, "NAME")?,
                    u.text("_chip_"),
                    k,
                ]),
            )?;
            u.set(chip, "mouseChildren", Flag(false))?;
            field = u.send(
                this,
                "text",
                &[
                    Number(14.0),
                    u.get(u.class("SrpKeysWindow")?, "HEADING_COLOUR")?,
                    Flag(true),
                ],
            )?;
            u.set(field, "text", u.at(u.get(this, "kindNames")?, k)?)?;
            u.set(field, "x", Number(18.0))?;
            u.set(
                field,
                "y",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        ((u.number(u.get(u.class("SrpKeysWindow")?, "CHIP_HEIGHT")?))
                            - (u.number(u.get(field, "height")?)))
                            / (2.0),
                    )],
                )?,
            )?;
            u.send(chip, "addChild", &[field])?;
            g = u.get(chip, "graphics")?;
            u.send(g, "beginFill", &[Number(0.0), Number(0.01)])?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.add(&[u.get(field, "x")?, u.get(field, "width")?, Number(4.0)]),
                    u.get(u.class("SrpKeysWindow")?, "CHIP_HEIGHT")?,
                ],
            )?;
            u.send(g, "endFill", &[])?;
            u.send(
                g,
                "beginFill",
                &[u.get(
                    u.at(u.get(u.class("SrpKeysWindow")?, "KINDS")?, k)?,
                    "colour",
                )?],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(2.0),
                    Number(
                        (u.number(u.send(
                            u.class("Math")?,
                            "round",
                            &[Number(
                                (u.number(u.get(u.class("SrpKeysWindow")?, "CHIP_HEIGHT")?))
                                    / (2.0),
                            )],
                        )?)) - (5.0),
                    ),
                    Number(10.0),
                    Number(10.0),
                ],
            )?;
            u.send(g, "endFill", &[])?;
            u.set(chip, "x", at)?;
            u.send(
                chip,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "onChipOver")?,
                ],
            )?;
            u.send(
                chip,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "onChipOut")?,
                ],
            )?;
            u.send(u.get(this, "chips")?, "addChild", &[chip])?;
            at = Number(u.number(u.plus(
                at,
                u.add(&[u.get(field, "x")?, u.get(field, "width")?, Number(26.0)]),
            )));
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        u.set(
            u.get(this, "chips")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    x,
                    Number(((u.number(width)) - ((u.number(at)) - (26.0))) / (2.0)),
                )],
            )?,
        )?;
        u.set(
            u.get(this, "chips")?,
            "y",
            u.send(u.class("Math")?, "round", &[y])?,
        )?;
        u.send(u.get(this, "body")?, "addChild", &[u.get(this, "chips")?])?;
        let g2 = u.path(this, &["body", "graphics"])?;
        u.send(g2, "beginFill", &[Number(16777215.0), Number(0.07)])?;
        u.send(
            g2,
            "drawRect",
            &[
                x,
                u.add(&[
                    y,
                    u.get(u.class("SrpKeysWindow")?, "CHIP_HEIGHT")?,
                    u.get(u.class("SrpKeysWindow")?, "SPACE")?,
                ]),
                width,
                Number(1.0),
            ],
        )?;
        u.send(g2, "endFill", &[])?;
        Ok(Undefined)
    }

    fn on_chip_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            this,
            "focus",
            &[u.send(
                u.get(this, "chips")?,
                "getChildIndex",
                &[u.cast(u.get(event, "currentTarget")?, u.class("DisplayObject")?)],
            )?],
        )?;
        Ok(Undefined)
    }

    fn on_chip_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "focus", &[Number(-1.0)])?;
        Ok(Undefined)
    }

    fn focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let kind = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut key: Value;
        let mut faded: Value;
        let mut view: Value;

        {
            let iteration_values = u.get(this, "keyViews")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.at(iteration_values, key_of)?;
                if u.truth(u.get(key, "live")?) {
                    faded = Flag(u.truth({
                        let test = Flag(!u.equals(u.get(this, "awaitedHold")?, Number(-1.0)));
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(
                                !(u.truth(u.send(
                                    this,
                                    "canHold",
                                    &[u.get(key, "name")?, u.get(key, "rows")?],
                                )?)),
                            )
                        }
                    }));
                    u.set(
                        u.get(key, "sprite")?,
                        "alpha",
                        if (!(u.truth(faded)))
                            && ((u.equals(kind, Number(-1.0)))
                                || (!u.equals(
                                    u.send(u.get(key, "kinds")?, "indexOf", &[kind])?,
                                    Number(-1.0),
                                )))
                        {
                            Number(1.0)
                        } else {
                            u.get(u.class("SrpKeysWindow")?, "FADED")?
                        },
                    )?;
                }
            }
        }
        {
            let iteration_values = u.get(this, "rowViews")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                view = u.at(iteration_values, key_of)?;
                u.set(
                    u.get(view, "sprite")?,
                    "alpha",
                    if (u.equals(kind, Number(-1.0))) || (u.equals(u.get(view, "kind")?, kind)) {
                        Number(1.0)
                    } else {
                        u.get(u.class("SrpKeysWindow")?, "FADED")?
                    },
                )?;
            }
        }
        let mut k = Number(0.0);
        while u.compare(
            k,
            u.path(this, &["chips", "numChildren"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.set(
                u.send(u.get(this, "chips")?, "getChildAt", &[k])?,
                "alpha",
                if (u.equals(kind, Number(-1.0))) || (u.equals(k, kind)) {
                    Number(1.0)
                } else {
                    Number(0.5)
                },
            )?;
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn draw_lists(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let columns = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let width = Number(u.number(Value::arg(args, 3)));

        let mut left: Value;
        let mut piece: Value;
        let mut i: Value;
        let count = Number(f64::from(u.int(u.get(columns, "length")?)));
        let column_width = Number(u.number(u.send(
            u.class("Math")?,
            "floor",
            &[Number(
                ((u.number(width))
                    - (((u.number(count)) - (1.0))
                        * (u.number(u.get(u.class("SrpKeysWindow")?, "LIST_GAP")?))))
                    / (u.number(u.send(u.class("Math")?, "max", &[Number(1.0), count])?)),
            )],
        )?));
        let mut c = Number(0.0);
        while u.compare(c, count, Comparison::Less) {
            u.iteration()?;
            left = Number(u.number(u.plus(
                x,
                Number(
                    (u.number(c))
                        * (u.number(
                            u.plus(column_width, u.get(u.class("SrpKeysWindow")?, "LIST_GAP")?),
                        )),
                ),
            )));
            {
                let iteration_values = u.at(columns, c)?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    piece = u.at(iteration_values, key_of)?;
                    if u.get(piece, "rows")?.missing() {
                        u.send(
                            this,
                            "listHeading",
                            &[
                                u.get(piece, "section")?,
                                left,
                                u.plus(y, u.get(piece, "top")?),
                                column_width,
                            ],
                        )?;
                    } else {
                        i = Number(0.0);
                        while u.compare(i, u.path(piece, &["rows", "length"])?, Comparison::Less) {
                            u.iteration()?;
                            u.send(
                                this,
                                "listRow",
                                &[
                                    u.at(u.get(piece, "rows")?, i)?,
                                    left,
                                    u.add(&[
                                        y,
                                        u.get(piece, "top")?,
                                        Number(
                                            (u.number(i))
                                                * (u.number(
                                                    u.get(u.class("SrpKeysWindow")?, "LIST_ROW")?,
                                                )),
                                        ),
                                    ]),
                                    column_width,
                                ],
                            )?;
                            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                        }
                    }
                }
            }
            c = Number(f64::from(u.int(Number((u.number(c)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn list_heading(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let section = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let width = Number(u.number(Value::arg(args, 3)));

        let field = u.send(
            this,
            "text",
            &[
                Number(13.0),
                u.get(u.class("SrpKeysWindow")?, "HEADING_COLOUR")?,
                Flag(true),
            ],
        )?;
        u.set(
            field,
            "name",
            u.add(&[
                u.get(u.class("SrpKeysWindow")?, "NAME")?,
                u.text("_heading_"),
                u.path(this, &["body", "numChildren"])?,
            ]),
        )?;
        let heading = u.coerce(
            u.send(
                u.string(u.get(section, "heading")?),
                "replace",
                &[u.pattern("\\s*:\\s*$", "")?, u.text("")],
            )?,
            Kind::String,
        );
        u.set(field, "text", u.plus(heading, u.text(":")))?;
        u.set(field, "x", Number((u.number(x)) - (2.0)))?;
        u.set(field, "y", u.plus(y, Number(1.0)))?;
        u.send(u.get(this, "body")?, "addChild", &[field])?;
        let g = u.path(this, &["body", "graphics"])?;
        u.send(
            g,
            "beginFill",
            &[
                if u.equals(u.get(section, "kind")?, Number(-1.0)) {
                    u.get(u.class("SrpKeysWindow")?, "HEADING_COLOUR")?
                } else {
                    u.get(
                        u.at(
                            u.get(u.class("SrpKeysWindow")?, "KINDS")?,
                            u.get(section, "kind")?,
                        )?,
                        "colour",
                    )?
                },
                if u.equals(u.get(section, "kind")?, Number(-1.0)) {
                    Number(0.35)
                } else {
                    Number(0.8)
                },
            ],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                x,
                Number(
                    (u.number(u.plus(y, u.get(u.class("SrpKeysWindow")?, "LIST_HEADING")?)))
                        - (5.0),
                ),
                width,
                Number(2.0),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        Ok(Undefined)
    }

    fn uses_of(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let mut name: Value;
        let out = u.record(&[]);
        {
            let iteration_values = u.send(this, "shownRows", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                {
                    let iteration_values = u.list(&[
                        u.send(this, "keyName", &[row])?,
                        u.at(u.get(this, "holdKeys")?, u.get(row, "action_id")?)?,
                    ]);
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                        if (!name.missing()) && (!u.equals(name, u.text(""))) {
                            u.put(
                                out,
                                name,
                                u.plus(Number(f64::from(u.int(u.at(out, name)?))), Number(1.0)),
                            )?;
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    fn list_row_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(outer, "$this")?,
            "paintShared",
            &[u.get(outer, "view")?, Flag(true)],
        )?;
        Ok(Undefined)
    }

    fn list_row_callback_2(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(outer, "$this")?,
            "paintShared",
            &[u.get(outer, "view")?, Flag(false)],
        )?;
        Ok(Undefined)
    }

    fn list_row_callback_3(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(outer, &["view", "row", "hold"])?) {
            u.send(
                u.get(outer, "$this")?,
                "pressHold",
                &[u.path(outer, &["view", "row"])?],
            )?;
        } else {
            u.send(
                u.get(outer, "$this")?,
                "startWait",
                &[u.path(outer, &["view", "row"])?],
            )?;
        }
        Ok(Undefined)
    }

    fn list_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("view", Null)]);
        let row = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let width = Number(u.number(Value::arg(args, 3)));

        let sprite = u.construct(u.class("Sprite")?, &[])?;
        u.set(
            sprite,
            "name",
            u.add(&[
                u.get(u.class("SrpKeysWindow")?, "NAME")?,
                if u.truth(u.get(row, "hold")?) {
                    u.text("_hold_")
                } else {
                    u.text("_row_")
                },
                u.get(row, "action_id")?,
            ]),
        )?;
        u.set(sprite, "mouseChildren", Flag(false))?;
        u.set(sprite, "x", u.send(u.class("Math")?, "round", &[x])?)?;
        u.set(sprite, "y", u.send(u.class("Math")?, "round", &[y])?)?;
        u.set(
            scope,
            "view",
            u.record(&[
                ("row", row),
                ("sprite", sprite),
                (
                    "kind",
                    u.send(
                        u.class("SrpKeysWindow")?,
                        "kindOf",
                        &[u.get(row, "action_id")?],
                    )?,
                ),
                ("width", width),
            ]),
        )?;
        let held = u.coerce(u.send(this, "heldBy", &[row])?, Kind::String);
        let field = u.send(
            this,
            "text",
            &[
                Number(12.0),
                if u.truth(u.get(row, "hold")?) {
                    u.get(u.class("SrpKeysWindow")?, "HOLD_INK")?
                } else {
                    u.get(u.class("SrpKeysWindow")?, "INK")?
                },
                Flag(true),
            ],
        )?;
        u.set(
            field,
            "text",
            u.send(u.class("SrpKeysWindow")?, "label", &[row])?,
        )?;
        u.set(
            field,
            "x",
            if u.truth(u.get(row, "hold")?) {
                u.get(u.class("SrpKeysWindow")?, "HOLD_INDENT")?
            } else {
                Number(0.0)
            },
        )?;
        u.set(
            field,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    ((u.number(u.get(u.class("SrpKeysWindow")?, "LIST_ROW")?))
                        - (u.number(u.get(field, "height")?)))
                        / (2.0),
                )],
            )?,
        )?;
        u.send(
            u.class("SrpKeysWindow")?,
            "fitLine",
            &[
                field,
                Number(
                    (((u.number(width)) - (u.number(u.get(this, "keyBox")?))) - (8.0))
                        - (u.number(u.get(field, "x")?)),
                ),
            ],
        )?;
        u.send(sprite, "addChild", &[field])?;
        u.set(
            u.get(scope, "view")?,
            "keyName",
            if u.truth(u.get(row, "hold")?) {
                u.string(u.at(u.get(this, "holdKeys")?, u.get(row, "action_id")?)?)
            } else {
                u.send(this, "keyName", &[row])?
            },
        )?;
        u.set(
            u.get(scope, "view")?,
            "shared",
            Flag(u.compare(
                Number(f64::from(u.int(u.at(
                    u.get(this, "keyUses")?,
                    u.path(scope, &["view", "keyName"])?,
                )?))),
                Number(1.0),
                Comparison::Greater,
            )),
        )?;
        let key_field = u.send(
            this,
            "text",
            &[
                u.get(u.class("SrpKeysWindow")?, "KEY_FONT")?,
                if !u.equals(held, u.text("")) {
                    u.get(u.class("SrpKeysWindow")?, "HOLD_INK")?
                } else {
                    if u.truth(u.path(scope, &["view", "shared"])?) {
                        u.get(u.class("SrpKeysWindow")?, "SHARED_INK")?
                    } else {
                        Number(16777215.0)
                    }
                },
                Flag(true),
            ],
        )?;
        u.set(
            key_field,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "NONE")?,
        )?;
        u.set(
            key_field,
            "width",
            Number((u.number(u.get(this, "keyBox")?)) - (4.0)),
        )?;
        u.set(
            key_field,
            "height",
            Number((u.number(u.get(u.class("SrpKeysWindow")?, "LIST_ROW")?)) - (4.0)),
        )?;
        let centred = u.get(key_field, "defaultTextFormat")?;
        u.set(
            centred,
            "align",
            u.get(u.class("TextFormatAlign")?, "CENTER")?,
        )?;
        u.set(key_field, "defaultTextFormat", centred)?;
        u.set(
            key_field,
            "text",
            if !u.equals(held, u.text("")) {
                held
            } else {
                if !u.get(row, "key")?.missing() {
                    u.string(u.get(row, "key")?)
                } else {
                    u.text("")
                }
            },
        )?;
        u.set(
            key_field,
            "x",
            u.plus(
                Number((u.number(width)) - (u.number(u.get(this, "keyBox")?))),
                Number(2.0),
            ),
        )?;
        u.set(key_field, "y", Number(1.0))?;
        u.send(sprite, "addChild", &[key_field])?;
        u.set(u.get(scope, "view")?, "keyField", key_field)?;
        u.send(this, "paintRow", &[u.get(scope, "view")?, Flag(false)])?;
        u.send(
            sprite,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.bind(scope, list_row_callback),
            ],
        )?;
        u.send(
            sprite,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.bind(scope, list_row_callback_2),
            ],
        )?;
        u.send(
            sprite,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.bind(scope, list_row_callback_3),
            ],
        )?;
        u.send(u.get(this, "body")?, "addChild", &[sprite])?;
        u.send(u.get(this, "rowViews")?, "push", &[u.get(scope, "view")?])?;
        Ok(Undefined)
    }

    fn paint_shared(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let view = Value::arg(args, 0);
        let over = Flag(u.truth(Value::arg(args, 1)));
        let mut other: Value;
        {
            let iteration_values = u.get(this, "rowViews")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                other = u.at(iteration_values, key_of)?;
                if (u.equals(other, view))
                    || ((u.truth(u.get(view, "shared")?))
                        && (u.equals(u.get(other, "keyName")?, u.get(view, "keyName")?)))
                {
                    u.send(this, "paintRow", &[other, over])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn paint_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let view = Value::arg(args, 0);
        let over = Flag(u.truth(Value::arg(args, 1)));

        let g = u.path(view, &["sprite", "graphics"])?;
        u.send(g, "clear", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                Number(16777215.0),
                if u.truth(over) {
                    Number(0.07)
                } else {
                    Number(0.01)
                },
            ],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                Number(-4.0),
                Number(0.0),
                u.plus(u.get(view, "width")?, Number(4.0)),
                Number((u.number(u.get(u.class("SrpKeysWindow")?, "LIST_ROW")?)) - (1.0)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        let free = Flag(u.truth({
            let test = Flag(u.path(view, &["row", "key"])?.missing());
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.path(view, &["row", "key"])?, u.text("")))
            }
        }));
        let waiting = Flag(u.truth(if u.truth(u.path(view, &["row", "hold"])?) {
            Flag(u.equals(
                u.get(this, "awaitedHold")?,
                u.path(view, &["row", "action_id"])?,
            ))
        } else {
            Flag(u.equals(u.get(this, "awaited")?, u.get(view, "row")?))
        }));
        u.send(
            g,
            "lineStyle",
            &[
                Number(1.0),
                if u.truth(waiting) {
                    u.get(u.class("SrpKeysWindow")?, "AWAITED")?
                } else {
                    if u.truth(free) {
                        u.get(u.class("SrpKeysWindow")?, "BOX_EDGE_FREE")?
                    } else {
                        u.get(u.class("SrpKeysWindow")?, "BOX_EDGE")?
                    }
                },
                Number(1.0),
                Flag(true),
            ],
        )?;
        u.send(
            g,
            "beginFill",
            &[u.get(u.class("SrpKeysWindow")?, "BOX_FILL")?, Number(0.9)],
        )?;
        u.send(
            g,
            "drawRect",
            &[
                u.plus(
                    Number((u.number(u.get(view, "width")?)) - (u.number(u.get(this, "keyBox")?))),
                    Number(0.5),
                ),
                Number(1.5),
                Number((u.number(u.get(this, "keyBox")?)) - (1.0)),
                Number((u.number(u.get(u.class("SrpKeysWindow")?, "LIST_ROW")?)) - (4.0)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(g, "lineStyle", &[])?;
        if !u.equals(u.get(view, "kind")?, Number(-1.0)) {
            u.send(
                g,
                "beginFill",
                &[
                    u.get(
                        u.at(
                            u.get(u.class("SrpKeysWindow")?, "KINDS")?,
                            u.get(view, "kind")?,
                        )?,
                        "colour",
                    )?,
                    if u.truth(free) {
                        Number(0.3)
                    } else {
                        Number(0.9)
                    },
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(-4.0),
                    Number(2.0),
                    Number(2.0),
                    Number((u.number(u.get(u.class("SrpKeysWindow")?, "LIST_ROW")?)) - (5.0)),
                ],
            )?;
            u.send(g, "endFill", &[])?;
        }
        Ok(Undefined)
    }

    fn press_key_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let action = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.compare(action, Number(0.0), Comparison::GreaterEqual) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[
                    u.text("srp_bind_key"),
                    u.add(&[action, u.text(" "), u.get(outer, "code")?]),
                ],
            )?;
        } else if u.equals(action, u.get(u.class("SrpKeysWindow")?, "UNBIND")?) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.text("srp_unbind_key"), u.string(u.get(outer, "code")?)],
            )?;
        }
        Ok(Undefined)
    }

    fn press_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("code", Number(0.0))]);
        let view = Value::arg(args, 0);

        let key = u.at(u.get(this, "binder")?, u.get(view, "name")?)?;
        if (key.missing()) || (!u.get(this, "awaited")?.missing()) {
            return Ok(Undefined);
        }
        if !u.equals(u.get(this, "awaitedHold")?, Number(-1.0)) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[
                    u.text("srp_bind_hold"),
                    u.add(&[
                        u.get(this, "awaitedHold")?,
                        u.text(" "),
                        u.get(key, "code")?,
                    ]),
                ],
            )?;
            return Ok(Undefined);
        }
        if !u.get(u.class("SrpKeysWindow")?, "selector")?.missing() {
            u.set(scope, "code", u.get(key, "code")?)?;
            u.send(
                u.class("SrpKeysWindow")?,
                "selector",
                &[
                    u.record(&[
                        ("key", u.get(view, "name")?),
                        ("code", u.get(scope, "code")?),
                        ("keyName", u.get(key, "text")?),
                        ("actions", u.get(view, "rows")?),
                        ("rows", u.send(this, "shownRows", &[])?),
                        ("kinds", u.get(u.class("SrpKeysWindow")?, "KINDS")?),
                    ]),
                    u.bind(scope, press_key_callback),
                ],
            )?;
            return Ok(Undefined);
        }
        if u.compare(
            u.path(view, &["rows", "length"])?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.send(
                this,
                "startWait",
                &[u.at(u.get(view, "rows")?, Number(0.0))?],
            )?;
        }
        Ok(Undefined)
    }

    fn press_hold(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        if !u.get(this, "awaited")?.missing() {
            return Ok(Undefined);
        }
        if u.equals(u.get(this, "awaitedHold")?, u.get(row, "action_id")?) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[
                    u.text("srp_unbind_hold"),
                    u.string(u.get(row, "action_id")?),
                ],
            )?;
        } else {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.text("srp_hold_wait"), u.string(u.get(row, "action_id")?)],
            )?;
        }
        Ok(Undefined)
    }

    fn end_hold_wait(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.get(this, "awaitedHold")?, Number(-1.0)) {
            u.set(this, "awaitedHold", Number(-1.0))?;
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.text("srp_hold_wait"), u.text("")],
            )?;
        }
        Ok(Undefined)
    }

    fn start_wait(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);

        if (!u.get(this, "awaited")?.missing()) || (u.equals(u.get(row, "type")?, Number(0.0))) {
            return Ok(Undefined);
        }
        u.send(this, "endHoldWait", &[])?;
        u.set(this, "awaited", row)?;
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("start_bind_key"), u.get(row, "action_id")?],
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CANCEL")?,
                u.get(this, "onWaitEnd")?,
                Flag(true),
            ],
        )?;
        let carrier = u.construct(u.class("MovieClip")?, &[])?;
        u.set(carrier, "data", row)?;
        u.send(u.get(this, "body")?, "addChild", &[carrier])?;
        u.send(
            carrier,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("startBindKey")])?],
        )?;
        u.send(u.get(this, "body")?, "removeChild", &[carrier])?;
        u.send(this, "redrawWait", &[])?;
        Ok(Undefined)
    }

    fn on_wait_end(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "CANCEL")?,
                u.get(this, "onWaitEnd")?,
                Flag(true),
            ],
        )?;
        u.set(this, "awaited", Null)?;
        u.send(this, "redrawWait", &[])?;
        Ok(Undefined)
    }

    fn redraw_wait(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut view: Value;
        let mut key: Value;
        {
            let iteration_values = u.get(this, "rowViews")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                view = u.at(iteration_values, key_of)?;
                u.send(this, "paintRow", &[view, Flag(false)])?;
            }
        }
        {
            let iteration_values = u.get(this, "keyViews")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.at(iteration_values, key_of)?;
                if u.truth(u.get(key, "live")?) {
                    u.send(this, "paintCap", &[key, Flag(false)])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn draw_frame(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(u.number(Value::arg(args, 0)));
        let h = Number(u.number(Value::arg(args, 1)));

        let mut j: Value;
        let mut sx: Value;
        let mut sy: Value;
        let mut m: Value;
        let art = u.construct(u.class("SrpSettingsGround")?, &[])?;
        let g = u.path(this, &["frame", "graphics"])?;
        u.send(g, "clear", &[])?;
        let xs = u.list(&[
            Number(0.0),
            u.get(u.class("SrpKeysWindow")?, "FRAME_LEFT")?,
            Number(
                (u.number(u.get(art, "width")?))
                    - (u.number(u.get(u.class("SrpKeysWindow")?, "FRAME_RIGHT")?)),
            ),
            u.get(art, "width")?,
        ]);
        let ys = u.list(&[
            Number(0.0),
            u.get(u.class("SrpKeysWindow")?, "FRAME_TOP")?,
            Number(
                (u.number(u.get(art, "height")?))
                    - (u.number(u.get(u.class("SrpKeysWindow")?, "FRAME_BOTTOM")?)),
            ),
            u.get(art, "height")?,
        ]);
        let tx = u.list(&[
            Number(0.0),
            u.get(u.class("SrpKeysWindow")?, "FRAME_LEFT")?,
            Number((u.number(w)) - (u.number(u.get(u.class("SrpKeysWindow")?, "FRAME_RIGHT")?))),
            w,
        ]);
        let ty = u.list(&[
            Number(0.0),
            u.get(u.class("SrpKeysWindow")?, "FRAME_TOP")?,
            Number((u.number(h)) - (u.number(u.get(u.class("SrpKeysWindow")?, "FRAME_BOTTOM")?))),
            h,
        ]);
        let mut i = Number(0.0);
        while u.compare(i, Number(3.0), Comparison::Less) {
            u.iteration()?;
            j = Number(0.0);
            while u.compare(j, Number(3.0), Comparison::Less) {
                u.iteration()?;
                sx = Number(
                    ((u.number(u.at(tx, u.plus(i, Number(1.0)))?)) - (u.number(u.at(tx, i)?)))
                        / ((u.number(u.at(xs, u.plus(i, Number(1.0)))?))
                            - (u.number(u.at(xs, i)?))),
                );
                sy = Number(
                    ((u.number(u.at(ty, u.plus(j, Number(1.0)))?)) - (u.number(u.at(ty, j)?)))
                        / ((u.number(u.at(ys, u.plus(j, Number(1.0)))?))
                            - (u.number(u.at(ys, j)?))),
                );
                m = u.construct(
                    u.class("Matrix")?,
                    &[
                        sx,
                        Number(0.0),
                        Number(0.0),
                        sy,
                        Number(
                            (u.number(u.at(tx, i)?)) - ((u.number(u.at(xs, i)?)) * (u.number(sx))),
                        ),
                        Number(
                            (u.number(u.at(ty, j)?)) - ((u.number(u.at(ys, j)?)) * (u.number(sy))),
                        ),
                    ],
                )?;
                u.send(g, "beginBitmapFill", &[art, m, Flag(false), Flag(true)])?;
                u.send(
                    g,
                    "drawRect",
                    &[
                        u.at(tx, i)?,
                        u.at(ty, j)?,
                        Number(
                            (u.number(u.at(tx, u.plus(i, Number(1.0)))?))
                                - (u.number(u.at(tx, i)?)),
                        ),
                        Number(
                            (u.number(u.at(ty, u.plus(j, Number(1.0)))?))
                                - (u.number(u.at(ty, j)?)),
                        ),
                    ],
                )?;
                u.send(g, "endFill", &[])?;
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(u.path(this, &["panel", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["panel", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["panel", "graphics"])?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.send(u.path(this, &["panel", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(u.number(Value::arg(args, 0)));
        let colour = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let bold = Flag(u.truth(Value::arg(args, 2)));

        let stock = if !u.path(this, &["content", "parent"])?.missing() {
            u.cast(
                u.path(this, &["content", "parent", "textFieldLabel"])?,
                u.class("TextField")?,
            )
        } else {
            Null
        };
        let format = if !stock.missing() {
            u.send(stock, "getTextFormat", &[])?
        } else {
            u.construct(u.class("TextFormat")?, &[])?
        };
        u.set(format, "size", size)?;
        u.set(format, "color", colour)?;
        u.set(format, "bold", bold)?;
        u.set(format, "align", u.get(u.class("TextFormatAlign")?, "LEFT")?)?;
        u.set(format, "leading", Number(0.0))?;
        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(field, "embedFonts", {
            let test = Flag(!stock.missing());
            if !u.truth(test) {
                test
            } else {
                u.get(stock, "embedFonts")?
            }
        })?;
        u.set(field, "defaultTextFormat", format)?;
        u.set(
            field,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "mouseEnabled", Flag(false))?;
        Ok(field)
    }

    fn fit_line(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let width = Number(u.number(Value::arg(args, 1)));

        let height: Value;
        let format = u.get(field, "defaultTextFormat")?;
        let mut size = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(format, "size")?)))),
        ));

        while (u.compare(
            u.plus(u.get(field, "textWidth")?, Number(4.0)),
            width,
            Comparison::Greater,
        )) && (u.compare(size, Number(8.0), Comparison::Greater))
        {
            u.iteration()?;
            size = Number(f64::from(u.int(Number((u.number(size)) - 1.0))));
            u.set(format, "size", size)?;
            u.set(field, "defaultTextFormat", format)?;
            u.send(field, "setTextFormat", &[format])?;
        }
        if u.compare(
            u.plus(u.get(field, "textWidth")?, Number(4.0)),
            width,
            Comparison::Greater,
        ) {
            height = Number(u.number(u.plus(u.get(field, "textHeight")?, Number(4.0))));
            u.set(
                field,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            )?;
            u.set(
                field,
                "width",
                u.send(u.class("Math")?, "max", &[Number(4.0), width])?,
            )?;
            u.set(field, "height", height)?;
        }
        Ok(Undefined)
    }

    fn keyboard_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let y = Number(u.number(Value::arg(args, 0)));
        let mut x = Number(u.number(Value::arg(args, 1)));
        let keys = Value::arg(args, 2);
        let mut key: Value;
        let mut name: Value;
        let mut w: Value;
        {
            let iteration_values = keys;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.at(iteration_values, key_of)?;
                name = u.coerce(
                    if u.is(key, u.class("Array")?) {
                        u.at(key, Number(0.0))?
                    } else {
                        key
                    },
                    Kind::String,
                );
                w = Number(u.number(if u.is(key, u.class("Array")?) {
                    u.at(key, Number(1.0))?
                } else {
                    Number(1.0)
                }));
                if !u.equals(name, u.text("")) {
                    u.send(u.get(outer, "out")?, "push", &[u.list(&[name, x, y, w])])?;
                }
                x = Number(u.number(u.plus(x, w)));
            }
        }
        Ok(Undefined)
    }

    fn keyboard(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("out", Null)]);

        u.set(scope, "out", u.list(&[]))?;
        let row = u.bind(scope, keyboard_callback);
        u.call(
            row,
            &[
                Number(0.0),
                Number(0.0),
                u.list(&[
                    u.text("kESCAPE"),
                    u.list(&[u.text(""), Number(1.0)]),
                    u.text("kF1"),
                    u.text("kF2"),
                    u.text("kF3"),
                    u.text("kF4"),
                    u.list(&[u.text(""), Number(0.5)]),
                    u.text("kF5"),
                    u.text("kF6"),
                    u.text("kF7"),
                    u.text("kF8"),
                    u.list(&[u.text(""), Number(0.5)]),
                    u.text("kF9"),
                    u.text("kF10"),
                    u.text("kF11"),
                    u.text("kF12"),
                    u.list(&[u.text(""), Number(0.25)]),
                    u.text("kSYSRQ"),
                    u.text("kSCROLL"),
                    u.text("kPAUSE"),
                ]),
            ],
        )?;
        u.call(
            row,
            &[
                Number(1.25),
                Number(0.0),
                u.list(&[
                    u.text("kGRAVE"),
                    u.text("k1"),
                    u.text("k2"),
                    u.text("k3"),
                    u.text("k4"),
                    u.text("k5"),
                    u.text("k6"),
                    u.text("k7"),
                    u.text("k8"),
                    u.text("k9"),
                    u.text("k0"),
                    u.text("kMINUS"),
                    u.text("kEQUALS"),
                    u.list(&[u.text("kBACK"), Number(2.0)]),
                    u.list(&[u.text(""), Number(0.25)]),
                    u.text("kINSERT"),
                    u.text("kHOME"),
                    u.text("kPRIOR"),
                ]),
            ],
        )?;
        u.call(
            row,
            &[
                Number(2.25),
                Number(0.0),
                u.list(&[
                    u.list(&[u.text("kTAB"), Number(1.5)]),
                    u.text("kQ"),
                    u.text("kW"),
                    u.text("kE"),
                    u.text("kR"),
                    u.text("kT"),
                    u.text("kY"),
                    u.text("kU"),
                    u.text("kI"),
                    u.text("kO"),
                    u.text("kP"),
                    u.text("kLBRACKET"),
                    u.text("kRBRACKET"),
                    u.list(&[u.text("kBACKSLASH"), Number(1.5)]),
                    u.list(&[u.text(""), Number(0.25)]),
                    u.text("kDELETE"),
                    u.text("kEND"),
                    u.text("kNEXT"),
                ]),
            ],
        )?;
        u.call(
            row,
            &[
                Number(3.25),
                Number(0.0),
                u.list(&[
                    u.list(&[u.text("kCAPITAL"), Number(1.75)]),
                    u.text("kA"),
                    u.text("kS"),
                    u.text("kD"),
                    u.text("kF"),
                    u.text("kG"),
                    u.text("kH"),
                    u.text("kJ"),
                    u.text("kK"),
                    u.text("kL"),
                    u.text("kSEMICOLON"),
                    u.text("kAPOSTROPHE"),
                    u.list(&[u.text("kRETURN"), Number(2.25)]),
                ]),
            ],
        )?;
        u.call(
            row,
            &[
                Number(4.25),
                Number(0.0),
                u.list(&[
                    u.list(&[u.text("kLSHIFT"), Number(2.25)]),
                    u.text("kZ"),
                    u.text("kX"),
                    u.text("kC"),
                    u.text("kV"),
                    u.text("kB"),
                    u.text("kN"),
                    u.text("kM"),
                    u.text("kCOMMA"),
                    u.text("kPERIOD"),
                    u.text("kSLASH"),
                    u.list(&[u.text("kRSHIFT"), Number(2.75)]),
                    u.list(&[u.text(""), Number(1.25)]),
                    u.text("kUP"),
                ]),
            ],
        )?;
        u.call(
            row,
            &[
                Number(5.25),
                Number(0.0),
                u.list(&[
                    u.list(&[u.text("kLCONTROL"), Number(1.25)]),
                    u.list(&[u.text("kLWIN"), Number(1.25)]),
                    u.list(&[u.text("kLMENU"), Number(1.25)]),
                    u.list(&[u.text("kSPACE"), Number(6.25)]),
                    u.list(&[u.text("kRMENU"), Number(1.25)]),
                    u.list(&[u.text("kRWIN"), Number(1.25)]),
                    u.list(&[u.text("kAPPS"), Number(1.25)]),
                    u.list(&[u.text("kRCONTROL"), Number(1.25)]),
                    u.list(&[u.text(""), Number(0.25)]),
                    u.text("kLEFT"),
                    u.text("kDOWN"),
                    u.text("kRIGHT"),
                ]),
            ],
        )?;
        u.get(scope, "out")
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("_srp_keys_window"))?;
        u.set(this, "BUTTON", u.text("_srp_keys_button"))?;
        u.set(this, "BUTTON_HEIGHT", Number(26.0))?;
        u.set(this, "BUTTON_GAP", Number(10.0))?;
        u.set(this, "KEYS_FRAME", Number(2.0))?;
        u.set(
            this,
            "KINDS",
            u.list(&[
                u.record(&[
                    ("colour", Number(5224621.0)),
                    (
                        "ids",
                        u.list(&[
                            Number(4.0),
                            Number(5.0),
                            Number(6.0),
                            Number(7.0),
                            Number(8.0),
                            Number(11.0),
                            Number(12.0),
                            Number(13.0),
                            Number(14.0),
                        ]),
                    ),
                ]),
                u.record(&[
                    ("colour", Number(14914876.0)),
                    (
                        "ids",
                        u.list(&[
                            Number(9.0),
                            Number(10.0),
                            Number(29.0),
                            Number(30.0),
                            Number(33.0),
                            Number(35.0),
                            Number(36.0),
                            Number(37.0),
                            Number(38.0),
                            Number(39.0),
                            Number(40.0),
                            Number(41.0),
                            Number(42.0),
                            Number(90.0),
                            Number(92.0),
                            Number(93.0),
                            Number(94.0),
                            Number(95.0),
                            Number(96.0),
                            Number(97.0),
                            Number(98.0),
                            Number(53.0),
                            Number(54.0),
                        ]),
                    ),
                ]),
                u.record(&[
                    ("colour", Number(9749585.0)),
                    (
                        "ids",
                        u.list(&[
                            Number(32.0),
                            Number(57.0),
                            Number(58.0),
                            Number(59.0),
                            Number(60.0),
                            Number(61.0),
                            Number(62.0),
                            Number(74.0),
                            Number(75.0),
                            Number(76.0),
                            Number(77.0),
                            Number(78.0),
                            Number(79.0),
                            Number(80.0),
                            Number(81.0),
                            Number(82.0),
                            Number(83.0),
                            Number(84.0),
                            Number(85.0),
                            Number(86.0),
                            Number(87.0),
                            Number(88.0),
                            Number(89.0),
                        ]),
                    ),
                ]),
                u.record(&[
                    ("colour", Number(6202346.0)),
                    (
                        "ids",
                        u.list(&[
                            Number(34.0),
                            Number(55.0),
                            Number(63.0),
                            Number(71.0),
                            Number(91.0),
                        ]),
                    ),
                ]),
                u.record(&[
                    ("colour", Number(10721220.0)),
                    ("ids", u.list(&[Number(25.0), Number(26.0), Number(27.0)])),
                ]),
            ]),
        )?;
        u.set(this, "UNBIND", Number(-2.0))?;
        u.set(this, "KEYBOARD", u.send(this, "keyboard", &[])?)?;
        u.set(this, "DESK_UNITS", Number(18.25))?;
        u.set(this, "DESK_ROWS", Number(6.25))?;
        u.set(this, "MOUSE_GAP", Number(1.25))?;
        u.set(this, "MOUSE_UNITS", Number(3.4))?;
        u.set(
            this,
            "MOUSE",
            u.list(&[
                u.list(&[
                    u.text("mouse1"),
                    Number(0.0),
                    Number(0.0),
                    Number(1.0),
                    Number(3.0),
                ]),
                u.list(&[
                    u.text("mouse2"),
                    Number(2.4),
                    Number(0.0),
                    Number(1.0),
                    Number(3.0),
                ]),
                u.list(&[
                    u.text("mouse_wheel_up"),
                    Number(1.0),
                    Number(0.0),
                    Number(1.4),
                    Number(1.0),
                ]),
                u.list(&[
                    u.text("mouse3"),
                    Number(1.0),
                    Number(1.0),
                    Number(1.4),
                    Number(1.0),
                ]),
                u.list(&[
                    u.text("mouse_wheel_down"),
                    Number(1.0),
                    Number(2.0),
                    Number(1.4),
                    Number(1.0),
                ]),
                u.list(&[
                    u.text("mouse5"),
                    Number(-1.1),
                    Number(3.25),
                    Number(1.1),
                    Number(0.9),
                ]),
                u.list(&[
                    u.text("mouse4"),
                    Number(-1.1),
                    Number(4.15),
                    Number(1.1),
                    Number(0.9),
                ]),
            ]),
        )?;
        u.set(this, "MOUSE_HEIGHT", Number(5.25))?;
        u.set(this, "MAX_UNIT", Number(64.0))?;
        u.set(this, "MIN_UNIT", Number(32.0))?;
        u.set(this, "MAX_WIDTH", Number(1400.0))?;
        u.set(this, "FRAME_LEFT", Number(6.0))?;
        u.set(this, "FRAME_RIGHT", Number(6.0))?;
        u.set(this, "FRAME_TOP", Number(39.0))?;
        u.set(this, "FRAME_BOTTOM", Number(22.0))?;
        u.set(this, "TITLE_Y", Number(6.75))?;
        u.set(this, "CLOSE_RIGHT", Number(34.5))?;
        u.set(this, "CLOSE_SCALE", Number(0.756))?;
        u.set(this, "SIDE", Number(22.0))?;
        u.set(this, "SPACE", Number(9.0))?;
        u.set(this, "MARGIN", Number(12.0))?;
        u.set(this, "CHIP_HEIGHT", Number(22.0))?;
        u.set(this, "LIST_ROW", Number(19.0))?;
        u.set(this, "LIST_HEADING", Number(24.0))?;
        u.set(this, "LIST_GAP", Number(20.0))?;
        u.set(this, "LIST_COLUMN", Number(172.0))?;
        u.set(this, "KEY_BOX", Number(52.0))?;
        u.set(this, "KEY_FONT", Number(11.0))?;
        u.set(this, "MIN_ACTION_SIZE", Number(8.0))?;
        u.set(this, "HEADING_COLOUR", Number(11250350.0))?;
        u.set(this, "INK", Number(14342874.0))?;
        u.set(this, "FADED", Number(0.22))?;
        u.set(this, "BOX_FILL", Number(658188.0))?;
        u.set(this, "BOX_EDGE", Number(9409174.0))?;
        u.set(this, "BOX_EDGE_FREE", Number(4080198.0))?;
        u.set(this, "AWAITED", Number(15764004.0))?;
        u.set(this, "HOLD_INK", Number(10462892.0))?;
        u.set(this, "HOLD_INDENT", Number(10.0))?;
        u.set(this, "REFUSED", Number(13649210.0))?;
        u.set(this, "SHARED_INK", Number(9080208.0))?;
        Ok(Undefined)
    }

    fn build_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.set(this, "title", u.text(""))?;
        u.set(this, "kindNames", u.list(&[]))?;
        u.set(this, "binder", u.record(&[]))?;
        u.set(this, "byCode", u.record(&[]))?;
        u.set(this, "rowKeys", u.record(&[]))?;
        u.set(this, "holdActions", u.list(&[]))?;
        u.set(this, "holdKeys", u.record(&[]))?;
        u.set(this, "tapActions", u.record(&[]))?;
        u.set(this, "awaitedHold", Number(-1.0))?;
        u.set(this, "refusedKey", u.text(""))?;
        u.set(this, "holdMark", u.text(""))?;
        u.set(this, "moveQuestion", u.text(""))?;
        u.set(this, "keyHold", u.text(""))?;
        u.set(this, "keyViews", u.list(&[]))?;
        u.set(this, "rowViews", u.list(&[]))?;
        u.set(this, "unit", u.get(u.class("SrpKeysWindow")?, "MAX_UNIT")?)?;
        u.set(this, "keyUses", u.record(&[]))?;
        u.set(this, "keyBox", u.get(u.class("SrpKeysWindow")?, "KEY_BOX")?)?;
        u.set(this, "legendSize", Number(10.0))?;
        u.set(this, "actionSize", Number(10.0))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "content", content)?;
        u.set(this, "name", u.get(u.class("SrpKeysWindow")?, "NAME")?)?;
        u.set(this, "visible", Flag(false))?;
        u.set(this, "button", u.construct(u.class("SetingsButton")?, &[])?)?;
        u.set(
            u.get(this, "button")?,
            "name",
            u.get(u.class("SrpKeysWindow")?, "BUTTON")?,
        )?;
        u.set(u.get(this, "button")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "button")?, "focusable", Flag(true))?;
        u.set(u.get(this, "button")?, "toggle", Flag(false))?;
        u.set(u.get(this, "button")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "button")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onOpen")?],
        )?;
        u.send(content, "addChild", &[u.get(this, "button")?])?;
        u.set(this, "backdrop", u.construct(u.class("Sprite")?, &[])?)?;
        u.send(
            u.get(this, "backdrop")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onBackdrop")?,
            ],
        )?;
        u.send(this, "addChild", &[u.get(this, "backdrop")?])?;
        u.set(this, "panel", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            u.get(this, "panel")?,
            "name",
            u.plus(u.get(u.class("SrpKeysWindow")?, "NAME")?, u.text("_panel")),
        )?;
        u.send(this, "addChild", &[u.get(this, "panel")?])?;
        u.set(this, "frame", u.construct(u.class("Shape")?, &[])?)?;
        u.send(u.get(this, "panel")?, "addChild", &[u.get(this, "frame")?])?;
        u.set(
            this,
            "titleField",
            u.send(
                this,
                "text",
                &[Number(17.0), Number(13029585.0), Flag(true)],
            )?,
        )?;
        u.set(
            u.get(this, "titleField")?,
            "name",
            u.plus(u.get(u.class("SrpKeysWindow")?, "NAME")?, u.text("_title")),
        )?;
        u.send(
            u.get(this, "panel")?,
            "addChild",
            &[u.get(this, "titleField")?],
        )?;
        u.set(
            this,
            "closeButton",
            u.construct(u.class("ButtonCloseWindow2")?, &[])?,
        )?;
        u.set(
            u.get(this, "closeButton")?,
            "name",
            u.plus(u.get(u.class("SrpKeysWindow")?, "NAME")?, u.text("_close")),
        )?;
        u.set(u.get(this, "closeButton")?, "alpha", Number(1.0))?;
        u.set(
            u.get(this, "closeButton")?,
            "scaleX",
            u.set(
                u.get(this, "closeButton")?,
                "scaleY",
                u.get(u.class("SrpKeysWindow")?, "CLOSE_SCALE")?,
            )?,
        )?;
        u.send(
            u.get(this, "closeButton")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onClose")?],
        )?;
        u.send(
            u.get(this, "panel")?,
            "addChild",
            &[u.get(this, "closeButton")?],
        )?;
        u.set(this, "body", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            u.get(this, "body")?,
            "name",
            u.plus(u.get(u.class("SrpKeysWindow")?, "NAME")?, u.text("_body")),
        )?;
        u.send(u.get(this, "panel")?, "addChild", &[u.get(this, "body")?])?;
        u.set(this, "chips", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            u.get(this, "chips")?,
            "name",
            u.plus(u.get(u.class("SrpKeysWindow")?, "NAME")?, u.text("_chips")),
        )?;
        Ok(Undefined)
    }
}

pub mod srp_language {
    use super::*;
    pub const SRP_LANGUAGE: Panel = Panel {
        name: "SrpLanguage",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("GAMEPLAY_FRAME", Kind::Int),
            Field("MENU_WIDTH", Kind::Number),
            Method("restyle", restyle),
            Method("noteFormat", note_format),
            Method("text", text),
            Method("ask", ask),
        ],
        instance: &[
            Field("menu", Kind::Reference),
            Field("content", Kind::Reference),
            Field("label", Kind::Reference),
            Field("names", Kind::Reference),
            Field("saved", Kind::String),
            Field("running", Kind::String),
            Method("place", place),
            Method("answer", answer),
            Read("pending", get_pending),
            Read("restart", get_restart),
            Method("save", save),
            Method("revert", revert),
            Method("show", show),
            Method("layout", layout),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut control: Value;
        {
            let iteration_values = u.list(&[u.get(this, "label")?, u.get(this, "menu")?]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                control = u.at(iteration_values, key_of)?;
                u.send(
                    u.get(this, "content")?,
                    "setChildIndex",
                    &[
                        control,
                        Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
                    ],
                )?;
            }
        }
        u.send(this, "show", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpLanguage")?, "GAMEPLAY_FRAME")?,
        ) {
            u.send(u.class("SrpLanguage")?, "ask", &[Null])?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        if u.compare(u.get(values, "length")?, Number(6.0), Comparison::Less) {
            return Ok(Undefined);
        }
        u.set(u.get(this, "label")?, "text", u.at(values, Number(0.0))?)?;
        u.set(this, "saved", u.at(values, Number(2.0))?)?;
        u.set(this, "running", u.at(values, Number(3.0))?)?;
        u.set(this, "names", u.list(&[]))?;
        let labels = u.list(&[]);
        let mut i = Number(f64::from(u.int(Number(4.0))));
        while u.compare(
            u.plus(i, Number(1.0)),
            u.get(values, "length")?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(u.get(this, "names")?, "push", &[u.at(values, i)?])?;
            u.send(labels, "push", &[u.at(values, u.plus(i, Number(1.0)))?])?;
            i = Number(f64::from(u.int(u.plus(i, Number(2.0)))));
        }
        u.set(
            u.get(this, "menu")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[labels])?,
        )?;
        u.set(
            u.get(this, "menu")?,
            "menuRowCount",
            u.get(labels, "length")?,
        )?;
        u.send(this, "revert", &[])?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.compare(
                    u.path(this, &["menu", "selectedIndex"])?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                ));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.path(this, &["menu", "selectedIndex"])?,
                        u.path(this, &["names", "length"])?,
                        Comparison::Less,
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.at(
                        u.get(this, "names")?,
                        u.path(this, &["menu", "selectedIndex"])?,
                    )?,
                    u.get(this, "saved")?,
                ))
            }
        })))
    }

    fn get_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(
            !u.equals(u.get(this, "saved")?, u.get(this, "running")?),
        ))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "saved",
            u.at(
                u.get(this, "names")?,
                u.path(this, &["menu", "selectedIndex"])?,
            )?,
        )?;
        u.send(this, "show", &[])?;
        u.send(u.class("SrpLanguage")?, "ask", &[u.get(this, "saved")?])?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "menu")?,
            "selectedIndex",
            u.send(u.get(this, "names")?, "indexOf", &[u.get(this, "saved")?])?,
        )?;
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "label")?,
            "visible",
            u.set(u.get(this, "menu")?, "visible", {
                let test = Flag(u.equals(
                    u.path(this, &["content", "currentFrame"])?,
                    u.get(u.class("SrpLanguage")?, "GAMEPLAY_FRAME")?,
                ));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.path(this, &["names", "length"])?,
                        Number(0.0),
                        Comparison::Greater,
                    ))
                }
            })?,
        )?;
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let style = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let control_x = Number(u.number(Value::arg(args, 2)));
        let y = Number(u.number(Value::arg(args, 3)));
        let first = Number(u.number(Value::arg(args, 4)));
        u.send(
            u.class("SrpLanguage")?,
            "restyle",
            &[u.get(this, "label")?, style],
        )?;
        u.set(u.get(this, "label")?, "x", x)?;
        u.set(u.get(this, "label")?, "y", y)?;
        u.set(u.get(this, "menu")?, "x", control_x)?;
        u.set(u.get(this, "menu")?, "y", u.plus(y, first))?;
        Ok(Undefined)
    }

    fn restyle(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let heading = Value::arg(args, 1);

        let format = u.send(heading, "getTextFormat", &[])?;
        u.set(field, "embedFonts", u.get(heading, "embedFonts")?)?;
        u.set(field, "filters", u.get(heading, "filters")?)?;
        u.set(field, "defaultTextFormat", format)?;
        u.send(field, "setTextFormat", &[format])?;
        Ok(Undefined)
    }

    fn note_format(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);

        let stepper = u.cast(
            u.send(content, "getChildByName", &[u.text("_upload_speed")])?,
            u.class("OptionStepperCyclic2")?,
        );
        let format = if (!stepper.missing()) && (!u.get(stepper, "textField")?.missing()) {
            u.path(stepper, &["textField", "defaultTextFormat"])?
        } else {
            u.construct(
                u.class("TextFormat")?,
                &[u.text("$CalibriBold"), Number(15.0), Number(10264221.0)],
            )?
        };
        u.set(format, "align", u.get(u.class("TextFormatAlign")?, "LEFT")?)?;
        Ok(format)
    }

    fn text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let format = Value::arg(args, 0);
        let width = Number(u.number(Value::arg(args, 1)));
        let height = Number(u.number(Value::arg(args, 2)));

        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(field, "embedFonts", Flag(true))?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "mouseEnabled", Flag(false))?;
        u.set(field, "defaultTextFormat", format)?;
        u.set(field, "width", width)?;
        u.set(field, "height", height)?;
        Ok(field)
    }

    fn ask(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        match (|| -> Reply<Option<Value>> {
            if name.missing() {
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("srp_language")],
                )?;
            } else {
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("srp_language"), name],
                )?;
            }
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GAMEPLAY_FRAME", Number(1.0))?;
        u.set(this, "MENU_WIDTH", Number(184.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        let style = Value::arg(args, 1);
        u.set(this, "names", u.list(&[]))?;
        u.set(this, "saved", u.text(""))?;
        u.set(this, "running", u.text(""))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "label",
            u.send(
                u.class("SrpLanguage")?,
                "text",
                &[
                    u.get(style, "defaultTextFormat")?,
                    u.get(style, "width")?,
                    u.get(style, "height")?,
                ],
            )?,
        )?;
        u.send(
            u.class("SrpLanguage")?,
            "restyle",
            &[u.get(this, "label")?, style],
        )?;
        u.send(content, "addChild", &[u.get(this, "label")?])?;
        u.set(
            this,
            "menu",
            u.construct(u.class("DropdownMenuSkinned")?, &[])?,
        )?;
        u.set(u.get(this, "menu")?, "name", u.text("_srp_language"))?;
        u.set(u.get(this, "menu")?, "autoSize", u.text("none"))?;
        u.set(
            u.get(this, "menu")?,
            "dropdown",
            u.text("OptionScrollingList"),
        )?;
        u.set(
            u.get(this, "menu")?,
            "itemRenderer",
            u.text("OptionsListRenderer"),
        )?;
        u.set(u.get(this, "menu")?, "menuDirection", u.text("up"))?;
        u.set(u.get(this, "menu")?, "menuMargin", Number(0.0))?;
        u.set(u.get(this, "menu")?, "menuRowsFixed", Flag(false))?;
        u.set(
            u.get(this, "menu")?,
            "menuWidth",
            u.get(u.class("SrpLanguage")?, "MENU_WIDTH")?,
        )?;
        u.set(u.get(this, "menu")?, "menuWrapping", u.text("normal"))?;
        u.set(u.get(this, "menu")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "menu")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "menu")?,
            "width",
            u.get(u.class("SrpLanguage")?, "MENU_WIDTH")?,
        )?;
        u.set(u.get(this, "menu")?, "alpha", Number(1.0))?;
        u.send(content, "addChild", &[u.get(this, "menu")?])?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }
}

pub mod srp_mic_test {
    use super::*;
    pub const SRP_MIC_TEST: Panel = Panel {
        name: "SrpMicTest",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("SOUND_FRAME", Kind::Int),
            Field("VOLUME", Kind::String),
            Field("COLUMN", Kind::String),
            Field("STOP", Kind::String),
            Field("WIDTH", Kind::Number),
        ],
        instance: &[
            Field("button", Kind::Reference),
            Field("content", Kind::Reference),
            Field("answered", Kind::Boolean),
            Method("place", place),
            Method("layout", layout),
            Method("stop", stop),
            Method("answer", answer),
            Method("onPress", on_press),
            Method("slider", slider),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "button")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "show", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpMicTest")?, "SOUND_FRAME")?,
        ) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpMicTest")?, "NAME")?, Null],
            )?;
        }
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let top = Number(u.number(Value::arg(args, 0)));

        let column = u.cast(
            u.send(this, "slider", &[u.get(u.class("SrpMicTest")?, "COLUMN")?])?,
            u.class("DisplayObject")?,
        );
        if column.missing() {
            return Ok(Undefined);
        }
        u.set(u.get(this, "button")?, "x", u.get(column, "x")?)?;
        u.set(
            u.get(this, "button")?,
            "y",
            u.send(u.class("Math")?, "round", &[top])?,
        )?;
        u.set(
            u.get(this, "button")?,
            "width",
            u.get(u.class("SrpMicTest")?, "WIDTH")?,
        )?;
        Ok(Undefined)
    }

    fn stop(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "answered")?) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[
                    u.get(u.class("SrpMicTest")?, "NAME")?,
                    u.get(u.class("SrpMicTest")?, "STOP")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "button")?, "label", text)?;
        u.set(this, "answered", Flag(true))?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn on_press(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let volume = u.send(this, "slider", &[u.get(u.class("SrpMicTest")?, "VOLUME")?])?;
        if !volume.missing() {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[
                    u.get(u.class("SrpMicTest")?, "NAME")?,
                    u.string(u.send(
                        u.class("Math")?,
                        "round",
                        &[u.get(volume, "selectedIndex")?],
                    )?),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn slider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(
            if u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(u.class("SrpMicTest")?, "SOUND_FRAME")?,
            ) {
                u.at(u.get(this, "content")?, name)?
            } else {
                Null
            },
        )
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "button")?, "visible", {
            let test = Flag(u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(u.class("SrpMicTest")?, "SOUND_FRAME")?,
            ));
            if !u.truth(test) {
                test
            } else {
                u.get(this, "answered")?
            }
        })?;
        u.set(u.get(this, "button")?, "alpha", Number(1.0))?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srp_mic_test"))?;
        u.set(this, "SOUND_FRAME", Number(4.0))?;
        u.set(this, "VOLUME", u.text("_sound_сhat"))?;
        u.set(this, "COLUMN", u.text("_mic_sens"))?;
        u.set(this, "STOP", u.text("stop"))?;
        u.set(this, "WIDTH", Number(184.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(this, "button", u.construct(u.class("SetingsButton")?, &[])?)?;
        u.set(
            u.get(this, "button")?,
            "name",
            u.plus(u.text("_"), u.get(u.class("SrpMicTest")?, "NAME")?),
        )?;
        u.set(u.get(this, "button")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "button")?, "focusable", Flag(true))?;
        u.set(u.get(this, "button")?, "toggle", Flag(false))?;
        u.set(u.get(this, "button")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "button")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onPress")?],
        )?;
        u.send(content, "addChild", &[u.get(this, "button")?])?;
        Ok(Undefined)
    }
}

pub mod srp_microphone {
    use super::*;
    pub const SRP_MICROPHONE: Panel = Panel {
        name: "SrpMicrophone",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("USE", Kind::String),
            Field("SOUND_FRAME", Kind::Int),
            Field("WIDTH", Kind::Number),
            Field("ROWS", Kind::Int),
        ],
        instance: &[
            Field("menu", Kind::Reference),
            Field("content", Kind::Reference),
            Field("label", Kind::Reference),
            Field("ids", Kind::Reference),
            Field("saved", Kind::String),
            Method("place", place),
            Method("answer", answer),
            Read("pending", get_pending),
            Method("save", save),
            Method("revert", revert),
            Method("layout", layout),
            Method("onPress", on_press),
            Method("onPick", on_pick),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut control: Value;
        {
            let iteration_values = u.list(&[u.get(this, "label")?, u.get(this, "menu")?]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                control = u.at(iteration_values, key_of)?;
                u.send(
                    u.get(this, "content")?,
                    "setChildIndex",
                    &[
                        control,
                        Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
                    ],
                )?;
            }
        }
        u.send(this, "show", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpMicrophone")?, "SOUND_FRAME")?,
        ) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpMicrophone")?, "NAME")?, Null],
            )?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        if u.compare(u.get(values, "length")?, Number(3.0), Comparison::Less) {
            return Ok(Undefined);
        }
        let picked = u.coerce(
            if u.truth(u.get(this, "pending")?) {
                u.at(
                    u.get(this, "ids")?,
                    u.path(this, &["menu", "selectedIndex"])?,
                )?
            } else {
                Null
            },
            Kind::String,
        );
        u.set(u.get(this, "label")?, "text", u.at(values, Number(0.0))?)?;
        u.set(this, "saved", u.at(values, Number(2.0))?)?;
        u.set(this, "ids", u.list(&[u.text("")]))?;
        let names = u.list(&[u.at(values, Number(1.0))?]);
        let mut i = Number(f64::from(u.int(Number(3.0))));
        while u.compare(
            u.plus(i, Number(1.0)),
            u.get(values, "length")?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(u.get(this, "ids")?, "push", &[u.at(values, i)?])?;
            u.send(names, "push", &[u.at(values, u.plus(i, Number(1.0)))?])?;
            i = Number(f64::from(u.int(u.plus(i, Number(2.0)))));
        }
        u.set(
            u.get(this, "menu")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[names])?,
        )?;
        u.set(
            u.get(this, "menu")?,
            "menuRowCount",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    u.get(names, "length")?,
                    u.get(u.class("SrpMicrophone")?, "ROWS")?,
                ],
            )?,
        )?;
        let index = Number(f64::from(u.int(if !picked.missing() {
            u.send(u.get(this, "ids")?, "indexOf", &[picked])?
        } else {
            Number(-1.0)
        })));
        u.set(
            u.get(this, "menu")?,
            "selectedIndex",
            if u.compare(index, Number(0.0), Comparison::GreaterEqual) {
                index
            } else {
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(0.0),
                        u.send(u.get(this, "ids")?, "indexOf", &[u.get(this, "saved")?])?,
                    ],
                )?
            },
        )?;
        u.send(this, "show", &[])?;
        if (!picked.missing()) && (u.compare(index, Number(0.0), Comparison::Less)) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpMicrophone")?, "USE")?, Null],
            )?;
        }
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.compare(
                    u.path(this, &["menu", "selectedIndex"])?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                ));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.path(this, &["menu", "selectedIndex"])?,
                        u.path(this, &["ids", "length"])?,
                        Comparison::Less,
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.at(
                        u.get(this, "ids")?,
                        u.path(this, &["menu", "selectedIndex"])?,
                    )?,
                    u.get(this, "saved")?,
                ))
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "saved",
            u.at(
                u.get(this, "ids")?,
                u.path(this, &["menu", "selectedIndex"])?,
            )?,
        )?;
        u.send(
            u.class("SrpExe")?,
            "call",
            &[
                u.get(u.class("SrpMicrophone")?, "NAME")?,
                u.get(this, "saved")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "menu")?,
            "selectedIndex",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(u.get(this, "ids")?, "indexOf", &[u.get(this, "saved")?])?,
                ],
            )?,
        )?;
        if u.compare(
            u.path(this, &["ids", "length"])?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpMicrophone")?, "USE")?, Null],
            )?;
        }
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let style = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let top = Number(u.number(Value::arg(args, 2)));
        let drop = Number(u.number(Value::arg(args, 3)));
        let width = Number(u.number(Value::arg(args, 4)));
        u.set(
            u.get(this, "menu")?,
            "width",
            u.set(
                u.get(this, "menu")?,
                "menuWidth",
                u.send(u.class("Math")?, "round", &[width])?,
            )?,
        )?;
        u.send(
            u.class("SrpLanguage")?,
            "restyle",
            &[u.get(this, "label")?, style],
        )?;
        u.set(u.get(this, "label")?, "width", u.get(style, "width")?)?;
        u.set(u.get(this, "label")?, "height", u.get(style, "height")?)?;
        u.set(u.get(this, "label")?, "x", u.plus(x, u.get(style, "x")?))?;
        u.set(u.get(this, "label")?, "y", top)?;
        u.set(u.get(this, "menu")?, "x", x)?;
        u.set(
            u.get(this, "menu")?,
            "y",
            u.send(u.class("Math")?, "round", &[u.plus(top, drop)])?,
        )?;
        Ok(Number(u.number(u.plus(
            u.path(this, &["menu", "y"])?,
            u.path(this, &["menu", "height"])?,
        ))))
    }

    fn on_press(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!(u.truth(u.path(this, &["menu", "selected"])?)))
            && (u.compare(
                u.path(this, &["ids", "length"])?,
                Number(0.0),
                Comparison::Greater,
            ))
        {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpMicrophone")?, "NAME")?, Null],
            )?;
        }
        Ok(Undefined)
    }

    fn on_pick(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("SrpExe")?,
            "call",
            &[
                u.get(u.class("SrpMicrophone")?, "USE")?,
                if u.truth(u.get(this, "pending")?) {
                    u.at(
                        u.get(this, "ids")?,
                        u.path(this, &["menu", "selectedIndex"])?,
                    )?
                } else {
                    Null
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "label")?,
            "visible",
            u.set(u.get(this, "menu")?, "visible", {
                let test = Flag(u.equals(
                    u.path(this, &["content", "currentFrame"])?,
                    u.get(u.class("SrpMicrophone")?, "SOUND_FRAME")?,
                ));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.path(this, &["ids", "length"])?,
                        Number(0.0),
                        Comparison::Greater,
                    ))
                }
            })?,
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srp_microphone"))?;
        u.set(this, "USE", u.text("srp_microphone_use"))?;
        u.set(this, "SOUND_FRAME", Number(4.0))?;
        u.set(this, "WIDTH", Number(184.0))?;
        u.set(this, "ROWS", Number(9.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.set(this, "ids", u.list(&[]))?;
        u.set(this, "saved", u.text(""))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "label",
            u.send(
                u.class("SrpLanguage")?,
                "text",
                &[
                    u.construct(
                        u.class("TextFormat")?,
                        &[u.text("$CalibriBold"), Number(15.0), Number(10264221.0)],
                    )?,
                    u.get(u.class("SrpMicrophone")?, "WIDTH")?,
                    Number(20.0),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "label")?,
            "name",
            u.text("_srp_microphone_label"),
        )?;
        u.send(content, "addChild", &[u.get(this, "label")?])?;
        u.set(
            this,
            "menu",
            u.construct(u.class("DropdownMenuSkinned")?, &[])?,
        )?;
        u.set(
            u.get(this, "menu")?,
            "name",
            u.plus(u.text("_"), u.get(u.class("SrpMicrophone")?, "NAME")?),
        )?;
        u.set(u.get(this, "menu")?, "autoSize", u.text("none"))?;
        u.set(
            u.get(this, "menu")?,
            "dropdown",
            u.text("OptionScrollingList"),
        )?;
        u.set(
            u.get(this, "menu")?,
            "itemRenderer",
            u.text("OptionsListRenderer"),
        )?;
        u.set(u.get(this, "menu")?, "menuDirection", u.text("down"))?;
        u.set(u.get(this, "menu")?, "menuMargin", Number(0.0))?;
        u.set(u.get(this, "menu")?, "menuRowsFixed", Flag(false))?;
        u.set(
            u.get(this, "menu")?,
            "menuWidth",
            u.get(u.class("SrpMicrophone")?, "WIDTH")?,
        )?;
        u.set(u.get(this, "menu")?, "menuWrapping", u.text("normal"))?;
        u.set(u.get(this, "menu")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "menu")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "menu")?,
            "width",
            u.get(u.class("SrpMicrophone")?, "WIDTH")?,
        )?;
        u.set(u.get(this, "menu")?, "alpha", Number(1.0))?;
        u.send(
            u.get(this, "menu")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onPress")?,
            ],
        )?;
        u.send(
            u.get(this, "menu")?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "onPick")?],
        )?;
        u.send(content, "addChild", &[u.get(this, "menu")?])?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }
}

pub mod srp_mouse_slider {
    use super::*;
    pub const SRP_MOUSE_SLIDER: Panel = Panel {
        name: "SrpMouseSlider",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("FRAME", Kind::Int),
            Field("GREYED", Kind::Number),
            Method("times", times),
        ],
        instance: &[
            Field("name", Kind::String),
            Field("slider", Kind::Reference),
            Field("tip", Kind::String),
            Field("content", Kind::Reference),
            Field("step", Kind::Number),
            Field("saved", Kind::Int),
            Field("byDefault", Kind::Int),
            Field("off", Kind::Boolean),
            Method("place", place),
            Method("answer", answer),
            Read("visible", get_visible),
            Read("pending", get_pending),
            Method("save", save),
            Method("revert", revert),
            Method("toDefault", to_default),
            Method("show", show),
            Write("greyed", set_greyed),
            Method("hundredths", hundredths),
            Method("shown", shown),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "slider")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "shown", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpMouseSlider")?, "FRAME")?,
        ) {
            u.send(u.class("SrpExe")?, "call", &[u.get(this, "name")?, Null])?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if ((u.compare(u.get(values, "length")?, Number(6.0), Comparison::Less))
            || (!u.equals(u.at(values, Number(0.0))?, u.get(this, "name")?)))
            || (!(u.compare(
                Number(f64::from(u.int(u.at(values, Number(4.0))?))),
                Number(f64::from(u.int(u.at(values, Number(3.0))?))),
                Comparison::Greater,
            )))
        {
            return Ok(Undefined);
        }
        u.set(
            this,
            "tip",
            if u.compare(u.get(values, "length")?, Number(6.0), Comparison::Greater) {
                u.at(values, Number(6.0))?
            } else {
                u.text("")
            },
        )?;
        u.set(u.get(this, "slider")?, "label", u.at(values, Number(1.0))?)?;
        u.set(
            u.get(this, "slider")?,
            "dataProvider",
            u.record(&[
                (
                    "minimum",
                    Number((f64::from(u.int(u.at(values, Number(3.0))?))) / (100.0)),
                ),
                (
                    "maximum",
                    Number((f64::from(u.int(u.at(values, Number(4.0))?))) / (100.0)),
                ),
                ("snapInterval", u.get(this, "step")?),
            ]),
        )?;
        u.set(
            this,
            "byDefault",
            Number(f64::from(u.int(u.at(values, Number(5.0))?))),
        )?;
        u.set(
            this,
            "saved",
            Number(f64::from(u.int(u.at(values, Number(2.0))?))),
        )?;
        u.send(this, "revert", &[])?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn get_visible(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.path(this, &["slider", "visible"])?)))
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test =
                Flag(u.compare(u.get(this, "saved")?, Number(0.0), Comparison::GreaterEqual));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.send(this, "hundredths", &[])?, u.get(this, "saved")?))
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(this, "saved", u.send(this, "hundredths", &[])?)?;
        u.send(
            u.class("SrpExe")?,
            "call",
            &[u.get(this, "name")?, u.string(u.get(this, "saved")?)],
        )?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(u.get(this, "saved")?, Number(0.0), Comparison::GreaterEqual) {
            u.send(this, "show", &[u.get(this, "saved")?])?;
        }
        Ok(Undefined)
    }

    fn to_default(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(u.get(this, "saved")?, Number(0.0), Comparison::GreaterEqual) {
            u.send(this, "show", &[u.get(this, "byDefault")?])?;
        }
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let n = Number(f64::from(u.int(Value::arg(args, 0))));

        let on = Flag(u.truth(u.path(this, &["slider", "slider", "enabled"])?));
        u.set(u.path(this, &["slider", "slider"])?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "slider")?,
            "selectedIndex",
            Number((u.number(n)) / (100.0)),
        )?;
        u.send(u.path(this, &["slider", "slider"])?, "validateNow", &[])?;
        u.set(u.path(this, &["slider", "slider"])?, "enabled", on)?;
        Ok(Undefined)
    }

    fn set_greyed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "off", value)?;
        u.set(u.get(this, "slider")?, "greyed", value)?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn hundredths(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                (u.number(u.path(this, &["slider", "selectedIndex"])?)) * (100.0),
            )],
        )?))))
    }

    fn shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "slider")?, "visible", {
            let test = Flag(u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(u.class("SrpMouseSlider")?, "FRAME")?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(u.get(this, "saved")?, Number(0.0), Comparison::GreaterEqual))
            }
        })?;
        u.set(
            u.get(this, "slider")?,
            "alpha",
            if u.truth(u.get(this, "off")?) {
                u.get(u.class("SrpMouseSlider")?, "GREYED")?
            } else {
                Number(1.0)
            },
        )?;
        Ok(Undefined)
    }

    fn times(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(u.coerce(
            u.plus(u.text("x"), u.send(value, "toFixed", &[Number(2.0)])?),
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FRAME", Number(2.0))?;
        u.set(this, "GREYED", Number(0.45))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        let step = Number(u.number(Value::arg(args, 2)));
        let format = Value::arg(args, 3);
        u.set(this, "tip", u.text(""))?;
        u.set(this, "saved", Number(-1.0))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(this, "name", name)?;
        u.set(this, "step", step)?;
        u.set(
            this,
            "slider",
            u.construct(u.class("SrvOptionSlider")?, &[])?,
        )?;
        u.set(u.get(this, "slider")?, "name", u.plus(u.text("_"), name))?;
        u.set(u.get(this, "slider")?, "format", format)?;
        u.set(u.get(this, "slider")?, "editable", Flag(true))?;
        u.send(u.get(this, "slider")?, "spanLabel", &[])?;
        u.set(u.get(this, "slider")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "slider")?])?;
        Ok(Undefined)
    }
}

pub mod srp_mouse_vertical {
    use super::*;
    pub const SRP_MOUSE_VERTICAL: Panel = Panel {
        name: "SrpMouseVertical",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("LOCKED", Kind::String),
            Field("VERTICAL", Kind::String),
            Field("FRAME", Kind::Int),
            Field("GREYED", Kind::Number),
            Field("SIXTEEN_NINE", Kind::Number),
            Field("RANGE", Kind::Reference),
            Method("hundredths", hundredths),
        ],
        instance: &[
            Field("check", Kind::Reference),
            Field("slider", Kind::Reference),
            Field("content", Kind::Reference),
            Field("main", Kind::Reference),
            Field("saved", Kind::Int),
            Method("place", place),
            Method("bind", bind),
            Method("answerLock", answer_lock),
            Method("answerVertical", answer_vertical),
            Read("pending", get_pending),
            Read("verticalPending", get_vertical_pending),
            Method("save", save),
            Method("revert", revert),
            Read("locked", get_locked),
            Method("follow", follow),
            Method("followMain", follow_main),
            Method("show", show),
            Method("onLock", on_lock),
            Method("shown", shown),
            Method("ask", ask),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "check")?, "place", &[])?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "slider")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "shown", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpMouseVertical")?, "FRAME")?,
        ) {
            u.send(this, "ask", &[Null])?;
        }
        Ok(Undefined)
    }

    fn bind(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let stock = if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpMouseVertical")?, "FRAME")?,
        ) {
            u.cast(
                u.path(this, &["content", "_slider_mouse_sens"])?,
                u.class("SrvOptionSlider")?,
            )
        } else {
            Null
        };
        if !u.equals(stock, u.get(this, "main")?) {
            if !u.get(this, "main")?.missing() {
                u.send(
                    u.get(this, "main")?,
                    "removeEventListener",
                    &[u.text("clikIndexChange"), u.get(this, "followMain")?],
                )?;
            }
            u.set(this, "main", stock)?;
            if !u.get(this, "main")?.missing() {
                u.set(u.get(this, "main")?, "editable", Flag(true))?;
                u.send(
                    u.get(this, "main")?,
                    "addEventListener",
                    &[u.text("clikIndexChange"), u.get(this, "followMain")?],
                )?;
            }
        }
        if u.get(this, "main")?.missing() {
            u.send(this, "shown", &[])?;
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "slider")?,
            "dataProvider",
            u.record(&[
                ("minimum", u.path(this, &["main", "slider", "minimum"])?),
                ("maximum", u.path(this, &["main", "slider", "maximum"])?),
                (
                    "snapInterval",
                    u.path(this, &["main", "slider", "snapInterval"])?,
                ),
            ]),
        )?;
        u.send(this, "follow", &[])?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn answer_lock(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        u.send(u.get(this, "check")?, "answer", &[values])?;
        u.send(this, "revert", &[])?;
        Ok(Undefined)
    }

    fn answer_vertical(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if ((u.compare(u.get(values, "length")?, Number(3.0), Comparison::Less))
            || (!u.equals(
                u.at(values, Number(0.0))?,
                u.get(u.class("SrpMouseVertical")?, "VERTICAL")?,
            )))
            || (!(u.compare(
                Number(f64::from(u.int(u.at(values, Number(2.0))?))),
                Number(1.0),
                Comparison::GreaterEqual,
            )))
        {
            return Ok(Undefined);
        }
        u.set(u.get(this, "slider")?, "label", u.at(values, Number(1.0))?)?;
        u.set(
            this,
            "saved",
            Number(f64::from(u.int(u.at(values, Number(2.0))?))),
        )?;
        u.send(this, "revert", &[])?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.path(this, &["check", "pending"])?;
            if u.truth(test) {
                test
            } else {
                u.get(this, "verticalPending")?
            }
        })))
    }

    fn get_vertical_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater));
                if !u.truth(test) {
                    test
                } else {
                    Flag(!(u.truth(u.get(this, "locked")?)))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.send(
                        u.class("SrpMouseVertical")?,
                        "hundredths",
                        &[u.path(this, &["slider", "selectedIndex"])?],
                    )?,
                    u.get(this, "saved")?,
                ))
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let vertical = Number(f64::from(u.int(
            if u.truth(u.get(this, "verticalPending")?) {
                u.send(
                    u.class("SrpMouseVertical")?,
                    "hundredths",
                    &[u.path(this, &["slider", "selectedIndex"])?],
                )?
            } else {
                Number(-1.0)
            },
        )));
        if u.compare(vertical, Number(0.0), Comparison::Greater) {
            u.set(this, "saved", vertical)?;
        }
        u.send(u.get(this, "check")?, "save", &[])?;
        if u.compare(vertical, Number(0.0), Comparison::Greater) {
            u.send(this, "ask", &[u.string(vertical)])?;
        }
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "check")?, "revert", &[])?;
        if (!(u.truth(u.get(this, "locked")?)))
            && (u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater))
        {
            u.send(
                this,
                "show",
                &[Number((u.number(u.get(this, "saved")?)) / (100.0))],
            )?;
        }
        u.send(this, "follow", &[])?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn get_locked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.path(this, &["check", "box", "selected"])?)))
    }

    fn follow(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let on = Flag(!(u.truth(u.get(this, "locked")?)));
        u.send(this, "followMain", &[])?;
        u.set(u.get(this, "slider")?, "greyed", Flag(!(u.truth(on))))?;
        u.set(
            u.get(this, "slider")?,
            "alpha",
            if u.truth(on) {
                Number(1.0)
            } else {
                u.get(u.class("SrpMouseVertical")?, "GREYED")?
            },
        )?;
        Ok(Undefined)
    }

    fn follow_main(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "locked")?)) && (!u.get(this, "main")?.missing()) {
            u.send(
                this,
                "show",
                &[Number(
                    (u.number(u.path(this, &["main", "selectedIndex"])?))
                        * (u.number(u.get(u.class("SrpMouseVertical")?, "SIXTEEN_NINE")?)),
                )],
            )?;
        }
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let on = Flag(u.truth(u.path(this, &["slider", "slider", "enabled"])?));
        u.set(u.path(this, &["slider", "slider"])?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "slider")?,
            "selectedIndex",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.path(this, &["slider", "slider", "minimum"])?,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[u.path(this, &["slider", "slider", "maximum"])?, value],
                    )?,
                ],
            )?,
        )?;
        u.send(u.path(this, &["slider", "slider"])?, "validateNow", &[])?;
        u.set(u.path(this, &["slider", "slider"])?, "enabled", on)?;
        Ok(Undefined)
    }

    fn on_lock(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((!(u.truth(u.get(this, "locked")?)))
            && (!(u.truth(u.path(this, &["check", "savedOn"])?))))
            && (u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater))
        {
            u.send(
                this,
                "show",
                &[Number((u.number(u.get(this, "saved")?)) / (100.0))],
            )?;
        }
        u.send(this, "follow", &[])?;
        Ok(Undefined)
    }

    fn shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "slider")?, "visible", {
            let test = {
                let test = Flag(u.equals(
                    u.path(this, &["content", "currentFrame"])?,
                    u.get(u.class("SrpMouseVertical")?, "FRAME")?,
                ));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(u.get(this, "saved")?, Number(0.0), Comparison::Greater))
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["check", "box", "visible"])?
            }
        })?;
        Ok(Undefined)
    }

    fn hundredths(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "round",
            &[Number((u.number(value)) * (100.0))],
        )?))))
    }

    fn ask(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(
            u.class("SrpExe")?,
            "call",
            &[u.get(u.class("SrpMouseVertical")?, "VERTICAL")?, value],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "LOCKED", u.text("srp_mouse_vertical_locked"))?;
        u.set(this, "VERTICAL", u.text("srp_mouse_vertical"))?;
        u.set(this, "FRAME", Number(2.0))?;
        u.set(this, "GREYED", Number(0.45))?;
        u.set(this, "SIXTEEN_NINE", Number(0.5625))?;
        u.set(
            this,
            "RANGE",
            u.record(&[
                ("minimum", Number(0.01)),
                ("maximum", Number(10.0)),
                ("snapInterval", Number(0.01)),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.set(this, "saved", Number(-1.0))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "check",
            u.construct(
                u.class("SrpCheckOption")?,
                &[
                    content,
                    u.get(u.class("SrpMouseVertical")?, "LOCKED")?,
                    Number(0.0),
                    Number(0.0),
                    u.get(u.class("SrpMouseVertical")?, "FRAME")?,
                ],
            )?,
        )?;
        u.send(
            u.path(this, &["check", "box"])?,
            "addEventListener",
            &[u.get(u.class("Event")?, "SELECT")?, u.get(this, "onLock")?],
        )?;
        u.set(
            this,
            "slider",
            u.construct(u.class("SrvOptionSlider")?, &[])?,
        )?;
        u.set(
            u.get(this, "slider")?,
            "name",
            u.plus(
                u.text("_"),
                u.get(u.class("SrpMouseVertical")?, "VERTICAL")?,
            ),
        )?;
        u.set(
            u.get(this, "slider")?,
            "dataProvider",
            u.get(u.class("SrpMouseVertical")?, "RANGE")?,
        )?;
        u.set(u.get(this, "slider")?, "editable", Flag(true))?;
        u.send(u.get(this, "slider")?, "spanLabel", &[])?;
        u.set(u.get(this, "slider")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "slider")?])?;
        Ok(Undefined)
    }
}

pub mod srp_needs {
    use super::*;
    pub const SRP_NEEDS: Panel = Panel {
        name: "SrpNeeds",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("TEXT", Kind::Int),
            Field("SMAA_T2X", Kind::Int),
            Field("TAA", Kind::Int),
            Field("DIMMED", Kind::Number),
            Method("row", row),
            Field("ROWS", Kind::Reference),
            Field("CHOICES", Kind::Reference),
        ],
        instance: &[
            Field("content", Kind::Reference),
            Field("effects", Kind::Reference),
            Field("lists", Kind::Reference),
            Field("text", Kind::String),
            Field("hints", Kind::Reference),
            Method("texts", texts),
            Method("hint", hint),
            Method("bind", bind),
            Method("changed", changed),
            Method("unmet", unmet),
            Method("update", update),
            Method("needLine", need_line),
            Method("tip", tip),
            Method("picked", picked),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn row(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let choices = u.list(args.get(1..).unwrap_or_default());
        Ok(u.record(&[("name", name), ("choices", choices)]))
    }

    fn texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        u.set(
            this,
            "text",
            if u.compare(
                u.get(values, "length")?,
                u.get(u.class("SrpNeeds")?, "TEXT")?,
                Comparison::Greater,
            ) {
                u.at(values, u.get(u.class("SrpNeeds")?, "TEXT")?)?
            } else {
                Null
            },
        )?;
        u.send(this, "update", &[])?;
        Ok(Undefined)
    }

    fn hint(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let base = u.coerce(Value::arg(args, 1), Kind::String);
        u.put(u.get(this, "hints")?, control, base)?;
        u.send(u.class("SrpRendererChoice")?, "hint", &[control, base])?;
        Ok(Undefined)
    }

    fn bind(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut rule: Value;
        let mut need: Value;
        let mut control: Value;
        {
            let iteration_values = u.send(
                u.get(u.class("SrpNeeds")?, "ROWS")?,
                "concat",
                &[u.get(u.class("SrpNeeds")?, "CHOICES")?],
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                rule = u.at(iteration_values, key_of)?;
                {
                    let iteration_values = u.get(rule, "needs")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        need = u.at(iteration_values, key_of)?;
                        control = u.send(
                            u.get(this, "content")?,
                            "getChildByName",
                            &[u.get(need, "name")?],
                        )?;
                        if u.truth(control) {
                            u.send(
                                control,
                                "addEventListener",
                                &[u.text("clikIndexChange"), u.get(this, "changed")?],
                            )?;
                        }
                    }
                }
            }
        }
        u.send(this, "update", &[])?;
        Ok(Undefined)
    }

    fn changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "update", &[])?;
        Ok(Undefined)
    }

    fn unmet(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let needs = Value::arg(args, 0);
        let mut need: Value;
        let mut control: Value;

        let mut index: Value;
        let mut item: Value;
        {
            let iteration_values = needs;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                need = u.at(iteration_values, key_of)?;
                control = u.send(
                    u.get(this, "content")?,
                    "getChildByName",
                    &[u.get(need, "name")?],
                )?;
                if control.missing() {
                    return Ok(Null);
                }
                if u.compare(
                    u.send(
                        u.get(need, "choices")?,
                        "indexOf",
                        &[u.get(control, "selectedIndex")?],
                    )?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                ) {
                    return Ok(Null);
                }
            }
        }
        let first = u.send(
            u.get(this, "content")?,
            "getChildByName",
            &[u.get(u.at(needs, Number(0.0))?, "name")?],
        )?;
        let names = u.list(&[]);
        {
            let iteration_values = u.get(u.at(needs, Number(0.0))?, "choices")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                index = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                item = if u.truth(u.get(first, "dataProvider")?) {
                    u.at(u.get(first, "dataProvider")?, index)?
                } else {
                    Null
                };
                if !item.missing() {
                    u.send(
                        names,
                        "push",
                        &[if u.is(item, u.class("String")?) {
                            item
                        } else {
                            u.get(item, "label")?
                        }],
                    )?;
                }
            }
        }
        Ok(u.coerce(
            u.send(
                u.send(
                    u.send(
                        u.send(u.get(this, "text")?, "split", &[u.text("%1$s")])?,
                        "join",
                        &[u.get(first, "label")?],
                    )?,
                    "split",
                    &[u.text("%2$s")],
                )?,
                "join",
                &[u.send(names, "join", &[u.text(" / ")])?],
            )?,
            Kind::String,
        ))
    }

    fn update(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut line: Value;
        let mut rule: Value;
        let mut control: Value;
        let mut list: Value;
        if (u.get(this, "text")?.missing())
            || (!u.equals(u.path(this, &["content", "currentFrame"])?, Number(3.0)))
        {
            return Ok(Undefined);
        }
        {
            let iteration_values = u.get(u.class("SrpNeeds")?, "ROWS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                rule = u.at(iteration_values, key_of)?;
                line = u.coerce(
                    u.send(this, "unmet", &[u.get(rule, "needs")?])?,
                    Kind::String,
                );
                control = u.send(
                    u.get(this, "content")?,
                    "getChildByName",
                    &[u.get(rule, "dependent")?],
                )?;
                if control.missing() {
                    u.send(
                        u.get(this, "effects")?,
                        "need",
                        &[u.get(rule, "dependent")?, line],
                    )?;
                } else {
                    u.send(this, "needLine", &[control, line])?;
                }
            }
        }
        {
            let iteration_values = u.get(u.class("SrpNeeds")?, "CHOICES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                rule = u.at(iteration_values, key_of)?;
                list = u.get(u.at(u.get(this, "lists")?, u.get(rule, "list")?)?, "menu")?;
                line = u.coerce(
                    if u.compare(
                        u.send(
                            u.get(rule, "choices")?,
                            "indexOf",
                            &[u.get(list, "selectedIndex")?],
                        )?,
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ) {
                        u.send(this, "unmet", &[u.get(rule, "needs")?])?
                    } else {
                        Null
                    },
                    Kind::String,
                );
                u.set(
                    list,
                    "alpha",
                    if line.missing() {
                        Number(1.0)
                    } else {
                        u.get(u.class("SrpNeeds")?, "DIMMED")?
                    },
                )?;
                u.send(this, "tip", &[list, line])?;
            }
        }
        Ok(Undefined)
    }

    fn need_line(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let line = u.coerce(Value::arg(args, 1), Kind::String);
        if !u.equals(u.get(control, "enabled")?, Flag(line.missing())) {
            u.set(control, "enabled", Flag(line.missing()))?;
        }
        u.set(
            control,
            "alpha",
            if line.missing() {
                Number(1.0)
            } else {
                u.get(u.class("SrpNeeds")?, "DIMMED")?
            },
        )?;
        u.send(this, "tip", &[control, line])?;
        Ok(Undefined)
    }

    fn tip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let line = u.coerce(Value::arg(args, 1), Kind::String);

        let base = u.coerce(u.at(u.get(this, "hints")?, control)?, Kind::String);
        if !base.missing() {
            u.send(
                u.class("SrpRendererChoice")?,
                "hint",
                &[
                    u.cast(control, u.class("scaleform.clik.controls.ToolTip")?),
                    if line.missing() {
                        base
                    } else {
                        u.add(&[base, u.text("\x0a"), line])
                    },
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn picked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let mut rule: Value;
        let mut list: Value;
        let mut needed: Value;
        if u.get(this, "text")?.missing() {
            return Ok(Undefined);
        }
        {
            let iteration_values = u.get(u.class("SrpNeeds")?, "CHOICES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                rule = u.at(iteration_values, key_of)?;
                list = u.get(u.at(u.get(this, "lists")?, u.get(rule, "list")?)?, "menu")?;
                if ((!u.equals(u.get(event, "currentTarget")?, list))
                    || (u.compare(
                        u.send(
                            u.get(rule, "choices")?,
                            "indexOf",
                            &[u.get(list, "selectedIndex")?],
                        )?,
                        Number(0.0),
                        Comparison::Less,
                    )))
                    || (!(u.truth(u.send(this, "unmet", &[u.get(rule, "needs")?])?)))
                {
                    continue;
                }
                needed = u.send(
                    u.get(this, "content")?,
                    "getChildByName",
                    &[u.get(u.at(u.get(rule, "needs")?, Number(0.0))?, "name")?],
                )?;
                u.set(
                    needed,
                    "selectedIndex",
                    u.at(
                        u.get(u.at(u.get(rule, "needs")?, Number(0.0))?, "choices")?,
                        Number(0.0),
                    )?,
                )?;
                u.send(needed, "validateNow", &[])?;
            }
        }
        u.send(this, "update", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TEXT", Number(56.0))?;
        u.set(this, "SMAA_T2X", Number(3.0))?;
        u.set(this, "TAA", Number(4.0))?;
        u.set(this, "DIMMED", Number(0.5))?;
        u.set(
            this,
            "ROWS",
            u.list(&[
                u.record(&[
                    ("dependent", u.text("srp_smooth_reflections")),
                    (
                        "needs",
                        u.list(&[u.send(this, "row", &[u.text("_lighting_q"), Number(2.0)])?]),
                    ),
                ]),
                u.record(&[
                    ("dependent", u.text("_motion_blur")),
                    (
                        "needs",
                        u.list(&[
                            u.send(
                                this,
                                "row",
                                &[
                                    u.text("_post_process"),
                                    Number(1.0),
                                    Number(2.0),
                                    Number(3.0),
                                ],
                            )?,
                            u.send(
                                this,
                                "row",
                                &[
                                    u.text("_antialias"),
                                    u.get(this, "SMAA_T2X")?,
                                    u.get(this, "TAA")?,
                                ],
                            )?,
                        ]),
                    ),
                ]),
            ]),
        )?;
        u.set(
            this,
            "CHOICES",
            u.list(&[u.record(&[
                ("list", u.text("srp_render_scale")),
                ("choices", u.list(&[Number(3.0), Number(4.0)])),
                (
                    "needs",
                    u.list(&[u.send(this, "row", &[u.text("_antialias"), u.get(this, "TAA")?])?]),
                ),
            ])]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        let effects = Value::arg(args, 1);
        let lists = Value::arg(args, 2);
        let mut name: Value;
        u.set(
            this,
            "hints",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(this, "effects", effects)?;
        u.set(this, "lists", lists)?;
        {
            let iteration_values = lists;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(key_of, Kind::String);
                u.send(
                    u.get(u.at(lists, name)?, "menu")?,
                    "addEventListener",
                    &[u.text("listIndexChange"), u.get(this, "picked")?],
                )?;
            }
        }
        Ok(Undefined)
    }
}

pub mod srp_occlusion {
    use super::*;
    pub const SRP_OCCLUSION: Panel = Panel {
        name: "SrpOcclusion",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("FAST", Kind::Int),
            Field("ACCURATE", Kind::Int),
            Field("HIGH", Kind::Int),
            Field("ULTRA", Kind::Int),
            Field("CUSTOM", Kind::Int),
            Method("requiresAccurate", requires_accurate),
        ],
        instance: &[
            Field("picker", Kind::Reference),
            Field("changed", Kind::Reference),
            Field("content", Kind::Reference),
            Field("saved", Kind::String),
            Method("answer", answer),
            Read("ready", get_ready),
            Method("state", state),
            Read("pending", get_pending),
            Method("save", save),
            Method("revert", revert),
            Method("applyPreset", apply_preset),
            Method("onPick", on_pick),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if (!u.equals(u.get(values, "length")?, Number(6.0)))
            || ((!u.equals(u.at(values, Number(2.0))?, u.text("0")))
                && (!u.equals(u.at(values, Number(2.0))?, u.text("1"))))
        {
            return Ok(Undefined);
        }
        u.set(u.get(this, "picker")?, "label", u.at(values, Number(1.0))?)?;
        u.set(
            u.get(this, "picker")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.list(&[u.at(values, Number(5.0))?, u.at(values, Number(4.0))?])],
            )?,
        )?;
        u.set(this, "saved", u.at(values, Number(2.0))?)?;
        u.send(this, "revert", &[])?;
        Ok(Undefined)
    }

    fn get_ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "saved")?.missing()))
    }

    fn state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.equals(
                u.path(this, &["picker", "selectedIndex"])?,
                u.get(u.class("SrpOcclusion")?, "ACCURATE")?,
            ) {
                u.text("0")
            } else {
                u.text("1")
            },
            Kind::String,
        ))
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.get(this, "ready")?;
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.send(this, "state", &[])?, u.get(this, "saved")?))
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "pending")?)) {
            return Ok(Undefined);
        }
        u.set(this, "saved", u.send(this, "state", &[])?)?;
        u.send(
            u.class("SrpExe")?,
            "call",
            &[
                u.get(u.class("SrpOcclusion")?, "NAME")?,
                u.get(this, "saved")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "ready")?)) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "picker")?,
            "removeEventListener",
            &[u.text("clikIndexChange"), u.get(this, "onPick")?],
        )?;
        u.set(
            u.get(this, "picker")?,
            "selectedIndex",
            if u.equals(u.get(this, "saved")?, u.text("0")) {
                u.get(u.class("SrpOcclusion")?, "ACCURATE")?
            } else {
                u.get(u.class("SrpOcclusion")?, "FAST")?
            },
        )?;
        u.send(u.get(this, "picker")?, "invalidateSelectedIndex", &[])?;
        u.send(u.get(this, "picker")?, "validateNow", &[])?;
        u.send(
            u.get(this, "picker")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "onPick")?],
        )?;
        Ok(Undefined)
    }

    fn requires_accurate(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let preset = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = Flag(u.equals(preset, u.get(this, "HIGH")?));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(preset, u.get(this, "ULTRA")?))
            }
        })))
    }

    fn apply_preset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let preset = Number(f64::from(u.int(Value::arg(args, 0))));
        if (!(u.truth(u.get(this, "ready")?)))
            || (!(u.truth(u.send(u.class("SrpOcclusion")?, "requiresAccurate", &[preset])?)))
        {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "picker")?,
            "selectedIndex",
            u.get(u.class("SrpOcclusion")?, "ACCURATE")?,
        )?;
        u.send(u.get(this, "picker")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn on_pick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let preset = u.cast(
            u.at(u.get(this, "content")?, u.text("_overall_graphics"))?,
            u.class("OptionStepperCyclic")?,
        );
        if ((u.equals(
            u.path(this, &["picker", "selectedIndex"])?,
            u.get(u.class("SrpOcclusion")?, "FAST")?,
        )) && (u.truth(preset)))
            && (u.truth(u.send(
                u.class("SrpOcclusion")?,
                "requiresAccurate",
                &[u.get(preset, "selectedIndex")?],
            )?))
        {
            u.set(
                preset,
                "selectedIndex",
                u.get(u.class("SrpOcclusion")?, "CUSTOM")?,
            )?;
            u.send(preset, "validateNow", &[])?;
        }
        u.send(this, "changed", &[event])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srp_occlusion"))?;
        u.set(this, "ACCURATE", Number(1.0))?;
        u.set(this, "HIGH", Number(3.0))?;
        u.set(this, "ULTRA", Number(4.0))?;
        u.set(this, "CUSTOM", Number(5.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "picker",
            u.construct(u.class("OptionStepperCyclic")?, &[])?,
        )?;
        u.set(
            u.get(this, "picker")?,
            "name",
            u.plus(u.text("_"), u.get(u.class("SrpOcclusion")?, "NAME")?),
        )?;
        u.set(u.get(this, "picker")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "picker")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "picker")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "picker")?])?;
        Ok(Undefined)
    }
}

pub mod srp_renderer_choice {
    use super::*;
    pub const SRP_RENDERER_CHOICE: Panel = Panel {
        name: "SrpRendererChoice",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("LOW_LATENCY", Kind::String),
            Field("VIDEO_FRAME", Kind::Int),
            Field("DIRECTX", Kind::Int),
            Field("DXVK", Kind::Int),
            Field("RENDER_SCALE", Kind::String),
            Field("MENU_LEFT", Kind::Number),
            Method("style", style),
            Method("hint", hint),
            Method("named", named),
        ],
        instance: &[
            Field("menu", Kind::Reference),
            Field("vulkan", Kind::Reference),
            Field("effects", Kind::Reference),
            Field("needs", Kind::Reference),
            Field("limit", Kind::Reference),
            Field("renderScale", Kind::Reference),
            Field("occlusion", Kind::Reference),
            Field("borderless", Kind::Reference),
            Field("lowLatency", Kind::Reference),
            Field("content", Kind::Reference),
            Field("saved", Kind::String),
            Field("running", Kind::String),
            Method("listen", listen),
            Method("texts", texts),
            Method("place", place),
            Method("layout", layout),
            Method("answer", answer),
            Read("pending", get_pending),
            Read("restart", get_restart),
            Method("save", save),
            Method("revert", revert),
            Method("close", close),
            Method("onPick", on_pick),
            Method("state", state),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn style(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list = Value::arg(args, 0);
        u.set(list, "autoSize", u.text("none"))?;
        u.set(list, "dropdown", u.text("OptionScrollingList"))?;
        u.set(list, "itemRenderer", u.text("OptionsListRenderer"))?;
        u.set(list, "menuDirection", u.text("down"))?;
        u.set(list, "menuMargin", Number(0.0))?;
        u.set(
            list,
            "menuOffset",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[
                    Number(4.0),
                    Number(0.0),
                    Number(0.0),
                    u.get(this, "MENU_LEFT")?,
                ],
            )?,
        )?;
        u.set(
            list,
            "menuPadding",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[Number(5.0), Number(1.0), Number(5.0), Number(1.0)],
            )?,
        )?;
        u.set(list, "menuRowsFixed", Flag(false))?;
        u.set(list, "menuWidth", Number(184.0))?;
        u.set(list, "menuWrapping", u.text("normal"))?;
        u.set(list, "scrollBar", u.text(""))?;
        u.set(list, "focusable", Flag(true))?;
        Ok(Undefined)
    }

    fn hint(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let text = u.coerce(Value::arg(args, 1), Kind::String);
        u.set(
            control,
            "tooltipRendererName",
            u.text("SrvProfileTipRenderer"),
        )?;
        u.set(control, "tipData", u.record(&[("name", text)]))?;
        Ok(Undefined)
    }

    fn listen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let handler = Value::arg(args, 0);
        u.send(
            u.get(this, "menu")?,
            "addEventListener",
            &[u.text("listIndexChange"), handler],
        )?;
        u.send(u.get(this, "vulkan")?, "listen", &[handler])?;
        u.send(u.get(this, "effects")?, "listen", &[handler])?;
        u.send(u.get(this, "limit")?, "listen", &[handler])?;
        u.send(u.get(this, "renderScale")?, "listen", &[handler])?;
        u.set(u.get(this, "occlusion")?, "changed", handler)?;
        u.send(u.get(this, "borderless")?, "listen", &[handler])?;
        u.send(
            u.path(this, &["lowLatency", "box"])?,
            "addEventListener",
            &[u.get(u.class("Event")?, "SELECT")?, handler],
        )?;
        Ok(Undefined)
    }

    fn texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let directx = u.coerce(Value::arg(args, 0), Kind::String);
        let dxvk = u.coerce(Value::arg(args, 1), Kind::String);
        let options = u.coerce(Value::arg(args, 2), Kind::String);
        let hints = Value::arg(args, 3);

        let index = Number(f64::from(u.int(u.path(this, &["menu", "selectedIndex"])?)));
        u.set(
            u.get(this, "menu")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.list(&[directx, dxvk])],
            )?,
        )?;
        u.set(u.get(this, "menu")?, "selectedIndex", index)?;
        u.send(
            u.class("SrpRendererChoice")?,
            "hint",
            &[u.path(this, &["limit", "menu"])?, u.at(hints, Number(0.0))?],
        )?;
        u.send(
            u.class("SrpRendererChoice")?,
            "hint",
            &[
                u.path(this, &["lowLatency", "box"])?,
                u.at(hints, Number(2.0))?,
            ],
        )?;
        u.send(
            u.get(this, "vulkan")?,
            "texts",
            &[
                options,
                u.list(&[
                    u.at(hints, Number(1.0))?,
                    u.at(hints, Number(3.0))?,
                    u.at(hints, Number(4.0))?,
                ]),
            ],
        )?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.path(this, &["renderScale", "menu"])?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.path(this, &["occlusion", "picker"])?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.path(this, &["limit", "menu"])?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.path(this, &["borderless", "box"])?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(u.get(this, "lowLatency")?, "place", &[])?;
        u.send(u.get(this, "effects")?, "place", &[])?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.path(this, &["vulkan", "button"])?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.path(this, &["vulkan", "arrow"])?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "menu")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "show", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpRendererChoice")?, "VIDEO_FRAME")?,
        ) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpRendererChoice")?, "NAME")?, Null],
            )?;
            u.send(u.get(this, "vulkan")?, "ask", &[])?;
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.text("srp_dxvk_frame_limit"), Null],
            )?;
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpRendererChoice")?, "RENDER_SCALE")?, Null],
            )?;
            u.send(u.class("SrpExe")?, "call", &[u.text("srp_occlusion"), Null])?;
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.text("srp_borderless"), Null],
            )?;
            u.send(u.class("SrpExe")?, "call", &[u.text("srp_hud_texts"), Null])?;
        }
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let monitor = Value::arg(args, 0);
        let y = Number(u.number(Value::arg(args, 1)));
        let step = Number(u.number(Value::arg(args, 2)));
        let rows = Value::arg(args, 3);
        let preset = Value::arg(args, 4);
        let limit_y = Number(u.number(Value::arg(args, 5)));
        u.send(u.get(this, "limit")?, "layout", &[monitor, limit_y])?;
        u.send(
            u.get(this, "borderless")?,
            "layout",
            &[
                u.at(rows, Number(1.0))?,
                u.plus(
                    u.get(monitor, "x")?,
                    u.get(u.class("SrpRendererChoice")?, "MENU_LEFT")?,
                ),
            ],
        )?;
        u.set(u.get(this, "menu")?, "x", u.get(monitor, "x")?)?;
        u.set(u.get(this, "menu")?, "y", y)?;
        u.set(u.get(this, "menu")?, "width", u.get(monitor, "width")?)?;
        u.send(
            u.get(this, "vulkan")?,
            "layout",
            &[u.get(this, "menu")?, u.plus(y, step), step, rows, preset],
        )?;
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if u.truth(u.send(
            u.class("SrpExtraEffects")?,
            "named",
            &[u.at(values, Number(0.0))?],
        )?) {
            u.send(u.get(this, "effects")?, "answer", &[values])?;
            u.send(this, "show", &[])?;
            return Ok(Undefined);
        }
        if u.equals(
            u.at(values, Number(0.0))?,
            u.get(u.class("SrpRendererChoice")?, "RENDER_SCALE")?,
        ) {
            u.send(u.get(this, "renderScale")?, "answer", &[values])?;
            u.send(this, "show", &[])?;
            return Ok(Undefined);
        }
        if u.equals(u.at(values, Number(0.0))?, u.text("srp_occlusion")) {
            u.send(u.get(this, "occlusion")?, "answer", &[values])?;
            u.send(this, "show", &[])?;
            return Ok(Undefined);
        }
        if u.equals(u.at(values, Number(0.0))?, u.text("srp_dxvk_frame_limit")) {
            u.send(u.get(this, "limit")?, "answer", &[values])?;
            u.send(this, "show", &[])?;
            return Ok(Undefined);
        }
        if u.equals(u.at(values, Number(0.0))?, u.text("srp_borderless")) {
            u.send(u.get(this, "borderless")?, "answer", &[values])?;
            u.send(this, "show", &[])?;
            return Ok(Undefined);
        }
        if u.equals(
            u.at(values, Number(0.0))?,
            u.get(u.class("SrpRendererChoice")?, "LOW_LATENCY")?,
        ) {
            u.send(
                u.get(this, "lowLatency")?,
                "answer",
                &[u.send(values, "slice", &[Number(1.0), Number(3.0)])?],
            )?;
            u.send(this, "show", &[])?;
            return Ok(Undefined);
        }
        if !u.equals(
            u.at(values, Number(0.0))?,
            u.get(u.class("SrpRendererChoice")?, "NAME")?,
        ) {
            u.send(u.get(this, "vulkan")?, "answer", &[values])?;
            u.send(this, "show", &[])?;
            return Ok(Undefined);
        }
        if ((u.compare(u.get(values, "length")?, Number(4.0), Comparison::Less))
            || ((!u.equals(u.at(values, Number(2.0))?, u.text("1")))
                && (!u.equals(u.at(values, Number(2.0))?, u.text("0")))))
            || ((!u.equals(u.at(values, Number(3.0))?, u.text("1")))
                && (!u.equals(u.at(values, Number(3.0))?, u.text("0"))))
        {
            return Ok(Undefined);
        }
        u.set(u.get(this, "menu")?, "label", u.at(values, Number(1.0))?)?;
        u.set(this, "saved", u.at(values, Number(2.0))?)?;
        u.set(this, "running", u.at(values, Number(3.0))?)?;
        u.set(
            u.get(this, "menu")?,
            "selectedIndex",
            if u.equals(u.get(this, "saved")?, u.text("1")) {
                u.get(u.class("SrpRendererChoice")?, "DXVK")?
            } else {
                u.get(u.class("SrpRendererChoice")?, "DIRECTX")?
            },
        )?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn named(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = {
                        let test = {
                            let test = {
                                let test = {
                                    let test = Flag(u.equals(name, u.get(this, "NAME")?));
                                    if u.truth(test) {
                                        test
                                    } else {
                                        Flag(u.equals(name, u.get(this, "RENDER_SCALE")?))
                                    }
                                };
                                if u.truth(test) {
                                    test
                                } else {
                                    Flag(u.equals(name, u.text("srp_occlusion")))
                                }
                            };
                            if u.truth(test) {
                                test
                            } else {
                                Flag(u.equals(name, u.text("srp_dxvk_frame_limit")))
                            }
                        };
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(name, u.text("srp_borderless")))
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(name, u.get(this, "LOW_LATENCY")?))
                    }
                };
                if u.truth(test) {
                    test
                } else {
                    u.send(u.class("SrpVulkanOptions")?, "named", &[name])?
                }
            };
            if u.truth(test) {
                test
            } else {
                u.send(u.class("SrpExtraEffects")?, "named", &[name])?
            }
        })))
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = {
                        let test = {
                            let test = {
                                let test = {
                                    let test = {
                                        let test =
                                            Flag(!u.equals(u.get(this, "saved")?, u.text("")));
                                        if !u.truth(test) {
                                            test
                                        } else {
                                            Flag(!u.equals(
                                                u.send(this, "state", &[])?,
                                                u.get(this, "saved")?,
                                            ))
                                        }
                                    };
                                    if u.truth(test) {
                                        test
                                    } else {
                                        u.path(this, &["vulkan", "pending"])?
                                    }
                                };
                                if u.truth(test) {
                                    test
                                } else {
                                    u.path(this, &["effects", "pending"])?
                                }
                            };
                            if u.truth(test) {
                                test
                            } else {
                                u.path(this, &["renderScale", "pending"])?
                            }
                        };
                        if u.truth(test) {
                            test
                        } else {
                            u.path(this, &["occlusion", "pending"])?
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        u.path(this, &["limit", "pending"])?
                    }
                };
                if u.truth(test) {
                    test
                } else {
                    u.path(this, &["borderless", "pending"])?
                }
            };
            if u.truth(test) {
                test
            } else {
                u.path(this, &["lowLatency", "pending"])?
            }
        })))
    }

    fn get_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = {
                        let test = {
                            let test =
                                Flag(!u.equals(u.get(this, "saved")?, u.get(this, "running")?));
                            if u.truth(test) {
                                test
                            } else {
                                u.path(this, &["vulkan", "restart"])?
                            }
                        };
                        if u.truth(test) {
                            test
                        } else {
                            u.path(this, &["effects", "restart"])?
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        u.path(this, &["renderScale", "restart"])?
                    }
                };
                if u.truth(test) {
                    test
                } else {
                    u.path(this, &["limit", "restart"])?
                }
            };
            if u.truth(test) {
                test
            } else {
                u.path(this, &["borderless", "restart"])?
            }
        })))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "vulkan")?, "save", &[])?;
        u.send(u.get(this, "effects")?, "save", &[])?;
        u.send(u.get(this, "limit")?, "save", &[])?;
        u.send(u.get(this, "renderScale")?, "save", &[])?;
        u.send(u.get(this, "occlusion")?, "save", &[])?;
        u.send(u.get(this, "borderless")?, "save", &[])?;
        u.send(u.get(this, "lowLatency")?, "save", &[])?;
        if (!u.equals(u.get(this, "saved")?, u.text("")))
            && (!u.equals(u.send(this, "state", &[])?, u.get(this, "saved")?))
        {
            u.set(this, "saved", u.send(this, "state", &[])?)?;
            u.send(
                u.class("SrpExe")?,
                "call",
                &[
                    u.get(u.class("SrpRendererChoice")?, "NAME")?,
                    u.get(this, "saved")?,
                ],
            )?;
        }
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "menu")?,
            "selectedIndex",
            if u.equals(u.get(this, "saved")?, u.text("1")) {
                u.get(u.class("SrpRendererChoice")?, "DXVK")?
            } else {
                u.get(u.class("SrpRendererChoice")?, "DIRECTX")?
            },
        )?;
        u.send(u.get(this, "vulkan")?, "revert", &[])?;
        u.send(u.get(this, "effects")?, "revert", &[])?;
        u.send(u.get(this, "limit")?, "revert", &[])?;
        u.send(u.get(this, "renderScale")?, "revert", &[])?;
        u.send(u.get(this, "occlusion")?, "revert", &[])?;
        u.send(u.get(this, "borderless")?, "revert", &[])?;
        u.send(u.get(this, "lowLatency")?, "revert", &[])?;
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.send(u.get(this, "vulkan")?, "close", &[])?;
            if u.truth(test) {
                test
            } else {
                u.send(u.get(this, "effects")?, "close", &[])?
            }
        })))
    }

    fn on_pick(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "show", &[])?;
        Ok(Undefined)
    }

    fn state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.equals(
                u.path(this, &["menu", "selectedIndex"])?,
                u.get(u.class("SrpRendererChoice")?, "DXVK")?,
            ) {
                u.text("1")
            } else {
                u.text("0")
            },
            Kind::String,
        ))
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "menu")?, "visible", {
            let test = {
                let test = {
                    let test = Flag(u.equals(
                        u.path(this, &["content", "currentFrame"])?,
                        u.get(u.class("SrpRendererChoice")?, "VIDEO_FRAME")?,
                    ));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(u.get(this, "saved")?, u.text("")))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.path(this, &["menu", "dataProvider"])?.missing())
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.path(this, &["menu", "dataProvider", "length"])?,
                    Number(2.0),
                ))
            }
        })?;
        u.send(
            u.get(this, "vulkan")?,
            "show",
            &[
                u.path(this, &["menu", "visible"])?,
                Flag(u.equals(
                    u.path(this, &["menu", "selectedIndex"])?,
                    u.get(u.class("SrpRendererChoice")?, "DXVK")?,
                )),
            ],
        )?;
        u.set(u.path(this, &["limit", "menu"])?, "visible", {
            let test = u.path(this, &["menu", "visible"])?;
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["limit", "ready"])?
            }
        })?;
        u.set(u.path(this, &["renderScale", "menu"])?, "visible", {
            let test = u.path(this, &["menu", "visible"])?;
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["renderScale", "ready"])?
            }
        })?;
        u.set(u.path(this, &["occlusion", "picker"])?, "visible", {
            let test = u.path(this, &["menu", "visible"])?;
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["occlusion", "ready"])?
            }
        })?;
        u.set(u.path(this, &["borderless", "box"])?, "visible", {
            let test = u.path(this, &["menu", "visible"])?;
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["borderless", "ready"])?
            }
        })?;
        u.set(u.path(this, &["lowLatency", "box"])?, "visible", {
            let test = u.path(this, &["menu", "visible"])?;
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["lowLatency", "ready"])?
            }
        })?;
        u.send(u.get(this, "needs")?, "update", &[])?;
        u.send(u.get(this, "effects")?, "refresh", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("srp_dxvk"))?;
        u.set(this, "LOW_LATENCY", u.text("srp_dxvk_low_latency"))?;
        u.set(this, "VIDEO_FRAME", Number(3.0))?;
        u.set(this, "DXVK", Number(1.0))?;
        u.set(this, "RENDER_SCALE", u.text("srp_render_scale"))?;
        u.set(this, "MENU_LEFT", Number(162.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);

        u.set(this, "saved", u.text(""))?;
        u.set(this, "running", u.text(""))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(
            this,
            "menu",
            u.construct(u.class("DropdownMenuSkinnedLabel")?, &[])?,
        )?;
        u.set(u.get(this, "menu")?, "name", u.text("_srp_renderer"))?;
        u.send(
            u.class("SrpRendererChoice")?,
            "style",
            &[u.get(this, "menu")?],
        )?;
        u.set(u.get(this, "menu")?, "menuRowCount", Number(2.0))?;
        u.set(u.get(this, "menu")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "menu")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "menu")?])?;
        u.send(
            u.get(this, "menu")?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "onPick")?],
        )?;
        u.set(
            this,
            "vulkan",
            u.construct(u.class("SrpVulkanOptions")?, &[content])?,
        )?;
        u.set(
            this,
            "effects",
            u.construct(
                u.class("SrpExtraEffects")?,
                &[content, u.get(this, "show")?],
            )?,
        )?;
        u.set(
            this,
            "limit",
            u.construct(u.class("SrpFrameLimit")?, &[content])?,
        )?;
        u.set(
            this,
            "renderScale",
            u.construct(
                u.class("SrpGraphicsList")?,
                &[
                    content,
                    u.get(u.class("SrpRendererChoice")?, "RENDER_SCALE")?,
                    u.text("_srp_render_scale"),
                ],
            )?,
        )?;
        let lists = u.record(&[]);
        u.put(
            lists,
            u.get(u.class("SrpRendererChoice")?, "RENDER_SCALE")?,
            u.get(this, "renderScale")?,
        )?;
        u.set(
            this,
            "needs",
            u.construct(
                u.class("SrpNeeds")?,
                &[content, u.get(this, "effects")?, lists],
            )?,
        )?;
        u.set(
            this,
            "occlusion",
            u.construct(u.class("SrpOcclusion")?, &[content])?,
        )?;
        u.set(
            this,
            "borderless",
            u.construct(u.class("SrpBorderless")?, &[content])?,
        )?;
        u.set(
            this,
            "lowLatency",
            u.construct(
                u.class("SrpCheckOption")?,
                &[
                    content,
                    u.get(u.class("SrpRendererChoice")?, "LOW_LATENCY")?,
                    Number(0.0),
                    Number(0.0),
                    u.get(u.class("SrpRendererChoice")?, "VIDEO_FRAME")?,
                ],
            )?,
        )?;
        Ok(Undefined)
    }
}

pub mod srp_settings_ground {
    use super::*;
    pub const SRP_SETTINGS_GROUND: Panel = Panel {
        name: "SrpSettingsGround",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(650.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(565.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod srp_video_tab {
    use super::*;
    pub const SRP_VIDEO_TAB: Panel = Panel {
        name: "SrpVideoTab",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("VIDEO_FRAME", Kind::Int),
            Field("ROW", Kind::Number),
            Field("GAP", Kind::Number),
            Field("LIMIT_UP", Kind::Number),
            Field("PICKER_STEP", Kind::Number),
            Field("moved", Kind::Reference),
            Field("step", Kind::Number),
            Field("limitY", Kind::Number),
            Read("shift", get_shift),
            Field("UNREAD", Kind::Reference),
            Field("HINTED", Kind::Reference),
            Method("hints", hints),
            Method("finish", finish),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn get_shift(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number((2.0) * (u.number(u.get(this, "step")?))))
    }

    fn hints(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        let renderer = Value::arg(args, 1);
        let readout = Value::arg(args, 2);
        let texts = Value::arg(args, 3);

        let mut name: Value;

        let controls = u.list(&[]);
        {
            let iteration_values = u.get(this, "HINTED")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(controls, "push", &[u.at(content, name)?])?;
            }
        }
        u.send(
            controls,
            "push",
            &[
                u.get(renderer, "menu")?,
                readout,
                u.path(renderer, &["renderScale", "menu"])?,
                u.path(renderer, &["occlusion", "picker"])?,
            ],
        )?;
        let mut i = Number(0.0);
        while (u.compare(i, u.get(controls, "length")?, Comparison::Less))
            && (u.compare(i, u.get(texts, "length")?, Comparison::Less))
        {
            u.iteration()?;
            if u.is(
                u.at(controls, i)?,
                u.class("scaleform.clik.controls.ToolTip")?,
            ) {
                u.send(
                    u.get(renderer, "needs")?,
                    "hint",
                    &[u.at(controls, i)?, u.at(texts, i)?],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn finish(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let settings = Value::arg(args, 0);
        let renderer = Value::arg(args, 1);

        let list_step: Value;
        let mut row: Value;
        let band: Value;
        let width: Value;
        let content = u.get(settings, "settings_content")?;
        if (content.missing())
            || (!u.equals(u.get(content, "currentFrame")?, u.get(this, "VIDEO_FRAME")?))
        {
            return Ok(Undefined);
        }
        let tabs = content;
        let gamma = u.get(tabs, "slider_gamma")?;
        let monitor = u.get(tabs, "_select_monitor")?;
        let resolution = u.get(tabs, "_fscr_resolution")?;
        let optimal = u.get(tabs, "button_optimal_video")?;
        let standard = u.get(tabs, "button_default_video")?;
        let panel = u.get(tabs, "bottomContainer")?;
        if (((((gamma.missing()) || (monitor.missing())) || (resolution.missing()))
            || (optimal.missing()))
            || (standard.missing()))
            || (panel.missing())
        {
            return Ok(Undefined);
        }
        let antialias = u.get(tabs, "_antialias")?;
        let filtering = u.get(tabs, "_filtering")?;
        if (antialias.missing()) || (filtering.missing()) {
            return Ok(Undefined);
        }
        let rows = u.list(&[
            resolution,
            u.get(tabs, "_fullscreen")?,
            u.get(tabs, "_vsync")?,
            antialias,
            filtering,
            gamma,
        ]);
        if !u.equals(optimal, u.get(this, "moved")?) {
            u.set(this, "moved", optimal)?;
            u.set(
                this,
                "step",
                Number((u.number(u.get(resolution, "y")?)) - (u.number(u.get(monitor, "y")?))),
            )?;
            list_step =
                Number((u.number(u.get(filtering, "y")?)) - (u.number(u.get(antialias, "y")?)));
            u.set(
                this,
                "limitY",
                Number(
                    (u.number(u.plus(u.get(antialias, "y")?, u.get(this, "shift")?)))
                        - (u.number(u.get(this, "LIMIT_UP")?)),
                ),
            )?;
            {
                let iteration_values = rows;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    if u.equals(row, antialias) {
                        u.set(row, "y", u.plus(u.get(this, "limitY")?, list_step))?;
                    } else if (u.equals(row, filtering)) || (u.equals(row, gamma)) {
                        {
                            let target_obj = row;
                            u.set(
                                target_obj,
                                "y",
                                u.plus(
                                    u.get(target_obj, "y")?,
                                    Number(
                                        (u.number(u.plus(
                                            u.get(this, "shift")?,
                                            u.get(this, "PICKER_STEP")?,
                                        ))) - (u.number(u.get(this, "LIMIT_UP")?)),
                                    ),
                                ),
                            )?
                        };
                    } else if !row.missing() {
                        {
                            let target_obj = row;
                            u.set(
                                target_obj,
                                "y",
                                u.plus(u.get(target_obj, "y")?, u.get(this, "shift")?),
                            )?
                        };
                    }
                }
            }
            band = Number(u.number(u.plus(u.get(this, "ROW")?, u.get(this, "step")?)));
            {
                let target_obj = panel;
                u.set(target_obj, "y", u.plus(u.get(target_obj, "y")?, band))?
            };
            {
                let target_obj = panel;
                u.set(
                    target_obj,
                    "height",
                    Number((u.number(u.get(target_obj, "height")?)) - (u.number(band))),
                )?
            };
            width = Number(
                ((u.number(u.get(optimal, "width")?)) - (u.number(u.get(this, "GAP")?))) / (2.0),
            );
            u.set(optimal, "width", u.set(standard, "width", width)?)?;
            u.set(
                standard,
                "x",
                u.add(&[u.get(optimal, "x")?, width, u.get(this, "GAP")?]),
            )?;
            u.set(
                optimal,
                "y",
                u.set(
                    standard,
                    "y",
                    u.plus(
                        u.get(panel, "y")?,
                        Number(
                            ((u.number(u.get(panel, "height")?))
                                - (u.number(u.get(optimal, "height")?)))
                                / (2.0),
                        ),
                    ),
                )?,
            )?;
        }
        u.send(
            rows,
            "splice",
            &[
                Number(3.0),
                Number(0.0),
                u.path(renderer, &["limit", "menu"])?,
            ],
        )?;
        u.send(
            renderer,
            "layout",
            &[
                monitor,
                u.plus(u.get(monitor, "y")?, u.get(this, "step")?),
                u.get(this, "step")?,
                rows,
                optimal,
                u.get(this, "limitY")?,
            ],
        )?;
        u.send(u.get(renderer, "needs")?, "bind", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "VIDEO_FRAME", Number(3.0))?;
        u.set(this, "ROW", Number(50.0))?;
        u.set(this, "GAP", Number(8.0))?;
        u.set(this, "LIMIT_UP", Number(7.0))?;
        u.set(this, "PICKER_STEP", Number(30.0))?;
        u.set(this, "step", Number(0.0))?;
        u.set(this, "limitY", Number(0.0))?;
        u.set(
            this,
            "UNREAD",
            u.list(&[
                u.text("_texture_q"),
                u.text("_geometry_q"),
                u.text("_decorations"),
            ]),
        )?;
        u.set(
            this,
            "HINTED",
            u.list(&[
                u.text("_fscr_resolution"),
                u.text("_fullscreen"),
                u.text("_antialias"),
                u.text("_overall_graphics"),
                u.text("_shadow_q"),
                u.text("_lighting_q"),
                u.text("_water_q"),
                u.text("_post_process"),
                u.text("_ao_q"),
                u.text("_particples_q"),
                u.text("_motion_blur"),
                u.text("_distance_detail"),
                u.text("_filtering"),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod srp_vulkan_options {
    use super::*;
    pub const SRP_VULKAN_OPTIONS: Panel = Panel {
        name: "SrpVulkanOptions",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("OVERLAY", Kind::String),
            Field("TEAR_FREE", Kind::String),
            Field("DEDICATED_GPU", Kind::String),
            Field("NAMES", Kind::Reference),
            Field("LISTS", Kind::Int),
            Field("PADDING", Kind::Number),
            Field("MARGIN", Kind::Number),
            Field("LAST_ROW", Kind::Number),
            Field("EDGE_LIGHT", Kind::Uint),
            Field("EDGE_DARK", Kind::Reference),
            Field("ARROW_SCALE", Kind::Number),
            Field("ART_ROOM", Kind::Reference),
            Field("SHADE", Kind::Int),
            Field("SHADE_DOWN", Kind::Int),
            Field("SHADE_ALPHA", Kind::Number),
            Method("named", named),
            Method("band", band),
            Method("surface", surface),
        ],
        instance: &[
            Field("button", Kind::Reference),
            Field("panel", Kind::Reference),
            Field("body", Kind::Reference),
            Field("frame", Kind::Reference),
            Field("shadow", Kind::Reference),
            Field("art", Kind::Reference),
            Field("hit", Kind::Reference),
            Field("swallow", Kind::Boolean),
            Field("arrow", Kind::Reference),
            Field("presetWidth", Kind::Number),
            Field("arrowWidth", Kind::Number),
            Field("arrowRoom", Kind::Number),
            Field("content", Kind::Reference),
            Field("panelWidth", Kind::Number),
            Field("panelHeight", Kind::Number),
            Field("controls", Kind::Reference),
            Field("saved", Kind::Reference),
            Field("running", Kind::Reference),
            Field("changed", Kind::Reference),
            Method("texts", texts),
            Read("ready", get_ready),
            Method("answer", answer),
            Method("ask", ask),
            Read("pending", get_pending),
            Read("restart", get_restart),
            Method("save", save),
            Method("revert", revert),
            Method("listen", listen),
            Read("open", get_open),
            Method("close", close),
            Method("onPress", on_press),
            Method("hold", hold),
            Method("onButtonDown", on_button_down),
            Method("onStagePress", on_stage_press),
            Field("panelX", Kind::Number),
            Method("size", size),
            Method("placeArrow", place_arrow),
            Method("arrowArt", arrow_art),
            Method("layout", layout),
            Method("buttonArt", button_art),
            Method("tab", tab),
            Method("outline", outline),
            Method("draw", draw),
            Method("shade", shade),
            Method("show", show),
            Method("value", value),
            Method("put", put),
            Method("onChange", on_change),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let label = u.coerce(Value::arg(args, 0), Kind::String);
        let hints = Value::arg(args, 1);

        u.set(u.get(this, "button")?, "label", label)?;
        u.send(this, "size", &[])?;
        let mut i = Number(0.0);
        while (u.compare(
            i,
            u.path(u.class("SrpVulkanOptions")?, &["NAMES", "length"])?,
            Comparison::Less,
        )) && (u.compare(i, u.get(hints, "length")?, Comparison::Less))
        {
            u.iteration()?;
            u.send(
                u.class("SrpRendererChoice")?,
                "hint",
                &[
                    u.at(
                        u.get(this, "controls")?,
                        u.at(u.get(u.class("SrpVulkanOptions")?, "NAMES")?, i)?,
                    )?,
                    u.at(hints, i)?,
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn get_ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut name: Value;
        if (u.path(this, &["button", "label"])?.missing())
            || (u.equals(u.path(this, &["button", "label"])?, u.text("")))
        {
            return Ok(Flag(false));
        }
        {
            let iteration_values = u.get(u.class("SrpVulkanOptions")?, "NAMES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if u.equals(u.at(u.get(this, "saved")?, name)?, u.text("")) {
                    return Ok(Flag(false));
                }
            }
        }
        Ok(Flag(true))
    }

    fn named(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(!u.equals(
            u.send(u.get(this, "NAMES")?, "indexOf", &[name])?,
            Number(-1.0),
        )))
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        let name = u.coerce(u.at(values, Number(0.0))?, Kind::String);
        let control = u.at(u.get(this, "controls")?, name)?;
        let list = u.cast(control, u.class("scaleform.clik.controls.DropdownMenu")?);
        if ((control.missing())
            || (u.compare(u.get(values, "length")?, Number(4.0), Comparison::Less)))
            || ((!list.missing())
                && (u.compare(u.get(values, "length")?, Number(5.0), Comparison::Less)))
        {
            return Ok(Undefined);
        }
        if !list.missing() {
            u.set(
                list,
                "dataProvider",
                u.construct(
                    u.class("scaleform.clik.data.DataProvider")?,
                    &[u.send(values, "slice", &[Number(4.0)])?],
                )?,
            )?;
            u.set(
                list,
                "menuRowCount",
                Number((u.number(u.get(values, "length")?)) - (4.0)),
            )?;
            u.set(list, "label", u.at(values, Number(1.0))?)?;
        } else {
            u.set(control, "label", u.at(values, Number(1.0))?)?;
        }
        u.put(u.get(this, "saved")?, name, u.at(values, Number(2.0))?)?;
        u.put(u.get(this, "running")?, name, u.at(values, Number(3.0))?)?;
        u.send(this, "put", &[name, u.at(u.get(this, "saved")?, name)?])?;
        Ok(Undefined)
    }

    fn ask(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        let mut name: Value;
        {
            let iteration_values = u.get(u.class("SrpVulkanOptions")?, "NAMES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(u.class("SrpExe")?, "call", &[name, Null])?;
            }
        }
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut name: Value;
        {
            let iteration_values = u.get(u.class("SrpVulkanOptions")?, "NAMES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if (!u.equals(u.at(u.get(this, "saved")?, name)?, u.text("")))
                    && (!u.equals(
                        u.send(this, "value", &[name])?,
                        u.at(u.get(this, "saved")?, name)?,
                    ))
                {
                    return Ok(Flag(true));
                }
            }
        }
        Ok(Flag(false))
    }

    fn get_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut name: Value;
        {
            let iteration_values = u.get(u.class("SrpVulkanOptions")?, "NAMES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if !u.equals(
                    u.at(u.get(this, "saved")?, name)?,
                    u.at(u.get(this, "running")?, name)?,
                ) {
                    return Ok(Flag(true));
                }
            }
        }
        Ok(Flag(false))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut name: Value;
        {
            let iteration_values = u.get(u.class("SrpVulkanOptions")?, "NAMES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if (!u.equals(u.at(u.get(this, "saved")?, name)?, u.text("")))
                    && (!u.equals(
                        u.send(this, "value", &[name])?,
                        u.at(u.get(this, "saved")?, name)?,
                    ))
                {
                    u.put(u.get(this, "saved")?, name, u.send(this, "value", &[name])?)?;
                    u.send(
                        u.class("SrpExe")?,
                        "call",
                        &[name, u.at(u.get(this, "saved")?, name)?],
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut name: Value;
        {
            let iteration_values = u.get(u.class("SrpVulkanOptions")?, "NAMES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if !u.equals(u.at(u.get(this, "saved")?, name)?, u.text("")) {
                    u.send(this, "put", &[name, u.at(u.get(this, "saved")?, name)?])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn listen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let handler = Value::arg(args, 0);
        u.set(this, "changed", handler)?;
        Ok(Undefined)
    }

    fn get_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.path(this, &["panel", "stage"])?.missing()))
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut list: Value;

        if !(u.truth(u.get(this, "open")?)) {
            return Ok(Flag(false));
        }
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.get(u.class("SrpVulkanOptions")?, "LISTS")?,
            Comparison::Less,
        ) {
            u.iteration()?;
            list = u.cast(
                u.at(
                    u.get(this, "controls")?,
                    u.at(u.get(u.class("SrpVulkanOptions")?, "NAMES")?, i)?,
                )?,
                u.class("scaleform.clik.controls.DropdownMenu")?,
            );
            if u.truth(u.get(list, "selected")?) {
                u.send(list, "close", &[])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let stage = u.path(this, &["panel", "stage"])?;
        u.send(
            stage,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onStagePress")?,
            ],
        )?;
        u.send(
            u.get(this, "button")?,
            "removeEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "hold")?],
        )?;
        u.send(
            u.path(this, &["panel", "parent"])?,
            "removeChild",
            &[u.get(this, "panel")?],
        )?;
        u.send(
            u.path(this, &["art", "parent"])?,
            "removeChild",
            &[u.get(this, "art")?],
        )?;
        u.send(u.get(this, "button")?, "validateNow", &[])?;
        u.send(
            u.get(this, "button")?,
            "gotoAndPlay",
            &[
                if u.truth(u.send(
                    u.get(this, "button")?,
                    "hitTestPoint",
                    &[u.get(stage, "mouseX")?, u.get(stage, "mouseY")?, Flag(true)],
                )?) {
                    u.text("over")
                } else {
                    u.text("up")
                },
            ],
        )?;
        u.set(
            u.get(this, "arrow")?,
            "scaleY",
            u.send(
                u.class("Math")?,
                "abs",
                &[u.path(this, &["arrow", "scaleY"])?],
            )?,
        )?;
        Ok(Flag(true))
    }

    fn on_press(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "swallow")?) {
            u.set(this, "swallow", Flag(false))?;
            return Ok(Undefined);
        }
        if (u.truth(u.send(this, "close", &[])?))
            || (!(u.truth(u.path(this, &["button", "enabled"])?)))
        {
            return Ok(Undefined);
        }
        u.send(
            u.class("scaleform.clik.managers.PopUpManager")?,
            "show",
            &[
                u.get(this, "panel")?,
                u.get(this, "panelX")?,
                u.plus(
                    u.path(this, &["button", "y"])?,
                    u.path(this, &["button", "height"])?,
                ),
                u.path(this, &["button", "parent"])?,
            ],
        )?;
        u.send(
            u.get(this, "content")?,
            "addChildAt",
            &[
                u.get(this, "art")?,
                u.send(
                    u.get(this, "content")?,
                    "getChildIndex",
                    &[u.get(this, "button")?],
                )?,
            ],
        )?;
        u.set(u.get(this, "art")?, "x", u.get(this, "panelX")?)?;
        u.set(
            u.get(this, "art")?,
            "y",
            u.plus(
                u.path(this, &["button", "y"])?,
                u.path(this, &["button", "height"])?,
            ),
        )?;
        u.send(
            u.path(this, &["panel", "stage"])?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onStagePress")?,
            ],
        )?;
        u.send(
            u.get(this, "button")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "hold")?,
                Flag(false),
                Number(-1.0),
            ],
        )?;
        u.send(this, "hold", &[Null])?;
        u.set(
            u.get(this, "arrow")?,
            "scaleY",
            Number(
                -(u.number(u.send(
                    u.class("Math")?,
                    "abs",
                    &[u.path(this, &["arrow", "scaleY"])?],
                )?)),
            ),
        )?;
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn hold(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(u.path(this, &["button", "currentLabel"])?, u.text("down")) {
            u.send(u.get(this, "button")?, "validateNow", &[])?;
            u.send(u.get(this, "button")?, "gotoAndPlay", &[u.text("down")])?;
        }
        Ok(Undefined)
    }

    fn on_button_down(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "swallow", Flag(false))?;
        Ok(Undefined)
    }

    fn on_stage_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let at = u.construct(
            u.class("Point")?,
            &[u.get(event, "stageX")?, u.get(event, "stageY")?],
        )?;
        let in_panel = u.send(u.get(this, "panel")?, "globalToLocal", &[at])?;
        let on_panel = Flag(u.truth({
            let test = {
                let test = {
                    let test = Flag(u.compare(
                        u.get(in_panel, "x")?,
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            u.get(in_panel, "y")?,
                            Number(0.0),
                            Comparison::GreaterEqual,
                        ))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.get(in_panel, "x")?,
                        u.get(this, "panelWidth")?,
                        Comparison::Less,
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.get(in_panel, "y")?,
                    u.get(this, "panelHeight")?,
                    Comparison::Less,
                ))
            }
        }));
        let on_button = Flag(u.truth(u.send(
            u.send(
                u.get(this, "button")?,
                "getBounds",
                &[u.path(this, &["panel", "stage"])?],
            )?,
            "containsPoint",
            &[at],
        )?));
        if u.truth(on_panel) {
            return Ok(Undefined);
        }
        u.send(this, "close", &[])?;
        u.set(this, "swallow", on_button)?;
        Ok(Undefined)
    }

    fn size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            u.get(this, "presetWidth")?,
            Number(0.0),
            Comparison::LessEqual,
        ) {
            return Ok(Undefined);
        }
        let text = if !u.path(this, &["button", "constraints"])?.missing() {
            u.send(
                u.path(this, &["button", "constraints"])?,
                "getElement",
                &[u.text("textField")],
            )?
        } else {
            Null
        };
        if (!text.missing()) && (u.equals(u.get(this, "arrowRoom")?, Number(0.0))) {
            u.set(
                this,
                "arrowRoom",
                u.plus(
                    Number(
                        (u.number(u.get(this, "arrowWidth")?))
                            * (u.number(u.get(u.class("SrpVulkanOptions")?, "ARROW_SCALE")?)),
                    ),
                    Number(8.0),
                ),
            )?;
            {
                let target_obj = text;
                u.set(
                    target_obj,
                    "right",
                    u.plus(u.get(target_obj, "right")?, u.get(this, "arrowRoom")?),
                )?
            };
        }
        u.set(u.get(this, "button")?, "width", u.get(this, "presetWidth")?)?;
        u.send(u.get(this, "button")?, "validateNow", &[])?;
        let room = Number(
            u.number(if !u.path(this, &["button", "textField"])?.missing() {
                Number(
                    (u.number(u.path(this, &["button", "textField", "width"])?))
                        * (u.number(u.path(this, &["button", "scaleX"])?)),
                )
            } else {
                u.get(this, "presetWidth")?
            }),
        );
        let needed = Number(
            u.number(if !u.path(this, &["button", "textField"])?.missing() {
                u.plus(
                    u.path(this, &["button", "textField", "textWidth"])?,
                    Number(8.0),
                )
            } else {
                Number(0.0)
            }),
        );
        if u.compare(needed, room, Comparison::Greater) {
            u.set(
                u.get(this, "button")?,
                "width",
                Number((u.number(u.plus(u.get(this, "presetWidth")?, needed))) - (u.number(room))),
            )?;
            u.send(u.get(this, "button")?, "validateNow", &[])?;
        }
        u.send(this, "placeArrow", &[])?;
        Ok(Undefined)
    }

    fn place_arrow(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let flip = Number(u.number(
            if u.compare(
                u.path(this, &["arrow", "scaleY"])?,
                Number(0.0),
                Comparison::Less,
            ) {
                Number(-1.0)
            } else {
                Number(1.0)
            },
        ));
        u.set(
            u.get(this, "arrow")?,
            "scaleX",
            u.get(u.class("SrpVulkanOptions")?, "ARROW_SCALE")?,
        )?;
        u.set(
            u.get(this, "arrow")?,
            "scaleY",
            Number(
                (u.number(flip)) * (u.number(u.get(u.class("SrpVulkanOptions")?, "ARROW_SCALE")?)),
            ),
        )?;
        u.set(
            u.get(this, "arrow")?,
            "x",
            Number(
                ((u.number(u.plus(
                    u.path(this, &["button", "x"])?,
                    u.path(this, &["button", "width"])?,
                ))) - ((u.number(u.get(this, "arrowRoom")?)) / (2.0)))
                    - (2.0),
            ),
        )?;
        u.set(
            u.get(this, "arrow")?,
            "y",
            u.plus(
                u.path(this, &["button", "y"])?,
                Number((u.number(u.path(this, &["button", "height"])?)) / (2.0)),
            ),
        )?;
        Ok(Undefined)
    }

    fn arrow_art(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let source = u.construct(u.class("DropdownMenuSkinnedLabel")?, &[])?;
        let art = u.send(source, "getChildAt", &[Number(0.0)])?;
        u.send(source, "removeChild", &[art])?;
        let box_ = u.send(art, "getBounds", &[art])?;
        let tip = u.construct(
            u.class("Rectangle")?,
            &[
                u.plus(
                    u.get(box_, "x")?,
                    Number((u.number(u.get(box_, "width")?)) * (0.8724)),
                ),
                u.plus(
                    u.get(box_, "y")?,
                    Number((u.number(u.get(box_, "height")?)) * (0.49)),
                ),
                Number((u.number(u.get(box_, "width")?)) * (0.0582)),
                Number((u.number(u.get(box_, "height")?)) * (0.12)),
            ],
        )?;
        let cut = u.construct(u.class("Shape")?, &[])?;
        u.send(u.get(cut, "graphics")?, "beginFill", &[Number(0.0)])?;
        u.send(
            u.get(cut, "graphics")?,
            "moveTo",
            &[
                Number((u.number(u.get(tip, "left")?)) - (0.6)),
                Number((u.number(u.get(tip, "top")?)) - (0.4)),
            ],
        )?;
        u.send(
            u.get(cut, "graphics")?,
            "lineTo",
            &[
                u.plus(u.get(tip, "right")?, Number(0.6)),
                Number((u.number(u.get(tip, "top")?)) - (0.4)),
            ],
        )?;
        u.send(
            u.get(cut, "graphics")?,
            "lineTo",
            &[
                u.plus(
                    u.get(tip, "x")?,
                    Number((u.number(u.get(tip, "width")?)) / (2.0)),
                ),
                u.plus(u.get(tip, "bottom")?, Number(0.6)),
            ],
        )?;
        u.send(
            u.get(cut, "graphics")?,
            "lineTo",
            &[
                Number((u.number(u.get(tip, "left")?)) - (0.6)),
                Number((u.number(u.get(tip, "top")?)) - (0.4)),
            ],
        )?;
        u.send(u.get(cut, "graphics")?, "endFill", &[])?;
        let middle = u.construct(
            u.class("Point")?,
            &[
                u.plus(
                    u.get(tip, "x")?,
                    Number((u.number(u.get(tip, "width")?)) / (2.0)),
                ),
                u.plus(
                    u.get(tip, "y")?,
                    Number((u.number(u.get(tip, "height")?)) / (2.0)),
                ),
            ],
        )?;
        u.set(
            this,
            "arrowWidth",
            u.plus(u.get(tip, "width")?, Number(1.2)),
        )?;
        u.set(
            art,
            "x",
            u.set(cut, "x", Number(-(u.number(u.get(middle, "x")?))))?,
        )?;
        u.set(
            art,
            "y",
            u.set(cut, "y", Number(-(u.number(u.get(middle, "y")?))))?,
        )?;
        let holder = u.construct(u.class("Sprite")?, &[])?;
        u.set(holder, "name", u.text("_srp_vulkan_arrow"))?;
        u.send(holder, "addChild", &[art])?;
        u.send(holder, "addChild", &[cut])?;
        u.set(art, "mask", cut)?;
        u.set(
            holder,
            "mouseEnabled",
            u.set(holder, "mouseChildren", Flag(false))?,
        )?;
        Ok(holder)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);
        let y = Number(u.number(Value::arg(args, 1)));
        let mut step = Number(u.number(Value::arg(args, 2)));
        let rows = Value::arg(args, 3);
        let preset = Value::arg(args, 4);

        let mut under: Value;
        let mut span: Value;

        let mut control: Value;
        u.set(this, "presetWidth", u.get(preset, "width")?)?;
        u.send(this, "size", &[])?;
        u.set(u.get(this, "button")?, "x", u.get(renderer, "x")?)?;
        u.set(
            u.get(this, "button")?,
            "y",
            u.plus(
                y,
                Number(
                    ((u.number(u.get(renderer, "height")?))
                        - (u.number(u.path(this, &["button", "height"])?)))
                        / (2.0),
                ),
            ),
        )?;
        u.send(this, "placeArrow", &[])?;
        u.set(
            this,
            "panelX",
            Number(
                (u.number(u.get(renderer, "x")?))
                    - (u.number(u.get(u.class("SrpVulkanOptions")?, "MARGIN")?)),
            ),
        )?;
        let gaps = Number(f64::from(u.int(Number(
            (u.number(u.path(u.class("SrpVulkanOptions")?, &["NAMES", "length"])?)) - (1.0),
        ))));
        let mut height = Number(u.number(u.add(&[
            Number((2.0) * (u.number(u.get(u.class("SrpVulkanOptions")?, "PADDING")?))),
            Number((u.number(gaps)) * (u.number(step))),
            u.get(u.class("SrpVulkanOptions")?, "LAST_ROW")?,
        ])));
        let top = Number(u.number(u.plus(
            u.path(this, &["button", "y"])?,
            u.path(this, &["button", "height"])?,
        )));
        let mut bottom = Number(u.number(u.plus(top, height)));
        {
            let iteration_values = rows;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                under = u.at(iteration_values, key_of)?;
                span = if !under.missing() {
                    u.send(under, "getBounds", &[u.path(this, &["button", "parent"])?])?
                } else {
                    Null
                };
                if ((!span.missing()) && (u.compare(u.get(span, "top")?, bottom, Comparison::Less)))
                    && (u.compare(u.get(span, "bottom")?, bottom, Comparison::Greater))
                {
                    bottom = Number(u.number(u.plus(u.get(span, "bottom")?, Number(2.0))));
                }
            }
        }
        step = Number(u.number(u.plus(
            step,
            Number(
                (((u.number(bottom)) - (u.number(top))) - (u.number(height))) / (u.number(gaps)),
            ),
        )));
        height = Number((u.number(bottom)) - (u.number(top)));
        let width = Number(u.number(u.plus(
            u.get(renderer, "width")?,
            Number((2.0) * (u.number(u.get(u.class("SrpVulkanOptions")?, "MARGIN")?))),
        )));
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(u.class("SrpVulkanOptions")?, &["NAMES", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            control = u.at(
                u.get(this, "controls")?,
                u.at(u.get(u.class("SrpVulkanOptions")?, "NAMES")?, i)?,
            )?;
            u.set(
                control,
                "x",
                Number(
                    (u.number(
                        if u.compare(
                            i,
                            u.get(u.class("SrpVulkanOptions")?, "LISTS")?,
                            Comparison::Less,
                        ) {
                            u.get(renderer, "x")?
                        } else {
                            u.get(u.at(rows, Number(1.0))?, "x")?
                        },
                    )) - (u.number(u.get(this, "panelX")?)),
                ),
            )?;
            u.set(
                control,
                "y",
                u.plus(
                    u.get(u.class("SrpVulkanOptions")?, "PADDING")?,
                    Number((u.number(i)) * (u.number(step))),
                ),
            )?;
            if u.compare(
                i,
                u.get(u.class("SrpVulkanOptions")?, "LISTS")?,
                Comparison::Less,
            ) {
                u.set(control, "width", u.get(renderer, "width")?)?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(this, "panelWidth", width)?;
        u.set(this, "panelHeight", height)?;
        if u.truth(u.get(this, "open")?) {
            u.set(u.get(this, "art")?, "x", u.get(this, "panelX")?)?;
            u.set(
                u.get(this, "art")?,
                "y",
                u.plus(
                    u.path(this, &["button", "y"])?,
                    u.path(this, &["button", "height"])?,
                ),
            )?;
            u.send(this, "draw", &[])?;
        }
        Ok(Undefined)
    }

    fn button_art(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let art = u.send(
            u.get(this, "button")?,
            "getBounds",
            &[u.get(this, "content")?],
        )?;
        u.construct(
            u.class("Rectangle")?,
            &[
                Number(
                    (u.number(u.plus(
                        u.get(art, "x")?,
                        u.path(u.class("SrpVulkanOptions")?, &["ART_ROOM", "left"])?,
                    ))) - (u.number(u.get(this, "panelX")?)),
                ),
                Number(
                    (u.number(u.plus(
                        u.get(art, "y")?,
                        u.path(u.class("SrpVulkanOptions")?, &["ART_ROOM", "top"])?,
                    ))) - (u.number(u.plus(
                        u.path(this, &["button", "y"])?,
                        u.path(this, &["button", "height"])?,
                    ))),
                ),
                Number(
                    ((u.number(u.get(art, "width")?))
                        - (u.number(u.path(u.class("SrpVulkanOptions")?, &["ART_ROOM", "left"])?)))
                        - (u.number(u.path(u.class("SrpVulkanOptions")?, &["ART_ROOM", "right"])?)),
                ),
                Number(
                    ((u.number(u.get(art, "height")?))
                        - (u.number(u.path(u.class("SrpVulkanOptions")?, &["ART_ROOM", "top"])?)))
                        - (u.number(
                            u.path(u.class("SrpVulkanOptions")?, &["ART_ROOM", "bottom"])?,
                        )),
                ),
            ],
        )
    }

    fn tab(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let art = u.send(this, "buttonArt", &[])?;
        let band = Number(u.number(u.plus(
            Number(1.0),
            u.path(u.class("SrpVulkanOptions")?, &["EDGE_DARK", "length"])?,
        )));
        let gap = Number((u.number(u.get(art, "left")?)) - (u.number(band)));
        u.construct(
            u.class("Rectangle")?,
            &[
                Number(0.0),
                Number(((u.number(u.get(art, "top")?)) - (u.number(gap))) - (u.number(band))),
                u.add(&[u.get(art, "right")?, gap, band]),
                Number(-(((u.number(u.get(art, "top")?)) - (u.number(gap))) - (u.number(band)))),
            ],
        )
    }

    fn outline(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let inset = Number(u.number(Value::arg(args, 1)));

        let w = Number(u.number(u.get(this, "panelWidth")?));
        let h = Number(u.number(u.get(this, "panelHeight")?));
        let i = Number(u.number(inset));
        let round = u.send(this, "tab", &[])?;
        let right = Number(u.number(u.get(round, "right")?));
        let top = Number(u.number(u.get(round, "top")?));
        u.send(g, "moveTo", &[i, u.plus(top, i)])?;
        u.send(
            g,
            "lineTo",
            &[Number((u.number(right)) - (u.number(i))), u.plus(top, i)],
        )?;
        u.send(g, "lineTo", &[Number((u.number(right)) - (u.number(i))), i])?;
        u.send(g, "lineTo", &[Number((u.number(w)) - (u.number(i))), i])?;
        u.send(
            g,
            "lineTo",
            &[
                Number((u.number(w)) - (u.number(i))),
                Number((u.number(h)) - (u.number(i))),
            ],
        )?;
        u.send(g, "lineTo", &[i, Number((u.number(h)) - (u.number(i)))])?;
        u.send(g, "lineTo", &[i, u.plus(top, i)])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let spread: Value;
        let back: Value;
        let g = u.path(this, &["frame", "graphics"])?;
        u.send(g, "clear", &[])?;
        let bands = u.send(
            u.list(&[u.get(u.class("SrpVulkanOptions")?, "EDGE_LIGHT")?]),
            "concat",
            &[u.get(u.class("SrpVulkanOptions")?, "EDGE_DARK")?],
        )?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(bands, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(g, "beginFill", &[u.at(bands, i)?])?;
            u.send(this, "outline", &[g, i])?;
            u.send(this, "outline", &[g, u.plus(i, Number(1.0))])?;
            u.send(g, "endFill", &[])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let inset = Number(u.number(u.get(bands, "length")?));
        let window = if !u.path(this, &["content", "parent"])?.missing() {
            u.send(
                u.path(this, &["content", "parent"])?,
                "getChildAt",
                &[Number(0.0)],
            )?
        } else {
            Null
        };
        let mut art = Null;
        let mut place = Null;
        if (!window.missing()) && (!u.path(this, &["frame", "stage"])?.missing()) {
            art = u.construct(u.class("SrpSettingsGround")?, &[])?;
            spread = u.send(window, "getBounds", &[window])?;
            place = u.construct(
                u.class("Matrix")?,
                &[
                    Number((u.number(u.get(spread, "width")?)) / (u.number(u.get(art, "width")?))),
                    Number(0.0),
                    Number(0.0),
                    Number(
                        (u.number(u.get(spread, "height")?)) / (u.number(u.get(art, "height")?)),
                    ),
                    u.get(spread, "x")?,
                    u.get(spread, "y")?,
                ],
            )?;
            u.send(
                place,
                "concat",
                &[u.path(window, &["transform", "concatenatedMatrix"])?],
            )?;
            back = u.path(this, &["frame", "transform", "concatenatedMatrix"])?;
            u.send(back, "invert", &[])?;
            u.send(place, "concat", &[back])?;
        }
        u.send(u.class("SrpVulkanOptions")?, "surface", &[g, art, place])?;
        u.send(
            g,
            "drawRect",
            &[
                inset,
                inset,
                Number((u.number(u.get(this, "panelWidth")?)) - ((2.0) * (u.number(inset)))),
                Number((u.number(u.get(this, "panelHeight")?)) - ((2.0) * (u.number(inset)))),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(u.class("SrpVulkanOptions")?, "surface", &[g, art, place])?;
        u.send(
            g,
            "drawRect",
            &[
                inset,
                Number(0.0),
                Number(
                    (u.number(u.get(u.send(this, "tab", &[])?, "right")?))
                        - ((2.0) * (u.number(inset))),
                ),
                inset,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(this, "shade", &[])?;
        u.send(u.path(this, &["hit", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["hit", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["hit", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(this, "panelWidth")?,
                u.get(this, "panelHeight")?,
            ],
        )?;
        u.send(u.path(this, &["hit", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn shade(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let g = u.path(this, &["shadow", "graphics"])?;
        u.send(g, "clear", &[])?;
        let round = u.send(this, "tab", &[])?;
        let w = Number(u.number(u.get(this, "panelWidth")?));
        let h = Number(u.number(u.get(this, "panelHeight")?));
        let r = Number(u.number(u.get(round, "right")?));
        let top = Number(u.number(u.get(round, "top")?));
        let mut k = Number(f64::from(u.int(Number(1.0))));
        while u.compare(
            k,
            u.get(u.class("SrpVulkanOptions")?, "SHADE")?,
            Comparison::LessEqual,
        ) {
            u.iteration()?;
            u.send(
                g,
                "beginFill",
                &[
                    Number(0.0),
                    u.send(u.class("SrpVulkanOptions")?, "band", &[k])?,
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(-(u.number(k))),
                    Number((u.number(u.plus(h, k))) - (1.0)),
                    u.plus(w, Number((2.0) * (u.number(k)))),
                    Number(1.0),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number((u.number(u.plus(w, k))) - (1.0)),
                    u.plus(Number(-(u.number(k))), Number(1.0)),
                    Number(1.0),
                    Number((u.number(u.plus(h, Number((2.0) * (u.number(k)))))) - (2.0)),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number((u.number(u.plus(r, k))) - (1.0)),
                    u.plus(Number((u.number(top)) - (u.number(k))), Number(1.0)),
                    Number(1.0),
                    Number((-(u.number(top))) - (1.0)),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(-(u.number(k))),
                    u.plus(Number((u.number(top)) - (u.number(k))), Number(1.0)),
                    Number(1.0),
                    Number(
                        (u.number(u.plus(
                            Number((u.number(h)) - (u.number(top))),
                            Number((2.0) * (u.number(k))),
                        ))) - (2.0),
                    ),
                ],
            )?;
            u.send(g, "endFill", &[])?;
            u.send(
                g,
                "beginFill",
                &[
                    Number(0.0),
                    u.send(
                        u.class("SrpVulkanOptions")?,
                        "band",
                        &[u.plus(k, u.get(u.class("SrpVulkanOptions")?, "SHADE_DOWN")?)],
                    )?,
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number(-(u.number(k))),
                    Number((u.number(top)) - (u.number(k))),
                    Number((u.number(u.plus(r, Number((2.0) * (u.number(k)))))) - (1.0)),
                    Number(1.0),
                ],
            )?;
            u.send(
                g,
                "drawRect",
                &[
                    Number((u.number(u.plus(r, k))) - (1.0)),
                    Number(-(u.number(k))),
                    u.plus(Number((u.number(w)) - (u.number(r))), Number(1.0)),
                    Number(1.0),
                ],
            )?;
            u.send(g, "endFill", &[])?;
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn band(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let k = Number(f64::from(u.int(Value::arg(args, 0))));

        let fade = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                Number((1.0) - (((u.number(k)) - (1.0)) / (u.number(u.get(this, "SHADE")?)))),
            ],
        )?));
        Ok(Number(
            ((u.number(u.get(this, "SHADE_ALPHA")?)) * (u.number(fade))) * (u.number(fade)),
        ))
    }

    fn surface(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let art = Value::arg(args, 1);
        let place = Value::arg(args, 2);
        if !art.missing() {
            u.send(g, "beginBitmapFill", &[art, place, Flag(false), Flag(true)])?;
        } else {
            u.send(
                g,
                "beginFill",
                &[u.at(
                    u.get(this, "EDGE_DARK")?,
                    Number((u.number(u.path(this, &["EDGE_DARK", "length"])?)) - (1.0)),
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let visible = Flag(u.truth(Value::arg(args, 0)));
        let enabled = Flag(u.truth(Value::arg(args, 1)));
        u.set(u.get(this, "button")?, "visible", {
            let test = visible;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "ready")?
            }
        })?;
        u.set(u.get(this, "button")?, "enabled", enabled)?;
        u.set(
            u.get(this, "arrow")?,
            "alpha",
            if u.truth(enabled) {
                Number(1.0)
            } else {
                Number(0.45)
            },
        )?;
        u.set(
            u.get(this, "arrow")?,
            "visible",
            u.path(this, &["button", "visible"])?,
        )?;
        if (!(u.truth(u.path(this, &["button", "visible"])?))) || (!(u.truth(enabled))) {
            u.send(this, "close", &[])?;
        }
        Ok(Undefined)
    }

    fn value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);

        let control = u.at(u.get(this, "controls")?, name)?;
        Ok(u.coerce(
            if u.is(control, u.class("scaleform.clik.controls.DropdownMenu")?) {
                u.string(u.get(control, "selectedIndex")?)
            } else {
                if u.truth(u.get(control, "selected")?) {
                    u.text("1")
                } else {
                    u.text("0")
                }
            },
            Kind::String,
        ))
    }

    fn put(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let state = u.coerce(Value::arg(args, 1), Kind::String);

        let control = u.at(u.get(this, "controls")?, name)?;
        if u.is(control, u.class("scaleform.clik.controls.DropdownMenu")?) {
            u.set(control, "selectedIndex", Number(f64::from(u.int(state))))?;
        } else {
            u.set(control, "selected", Flag(u.equals(state, u.text("1"))))?;
        }
        Ok(Undefined)
    }

    fn on_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !u.get(this, "changed")?.missing() {
            u.send(this, "changed", &[event])?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "OVERLAY", u.text("srp_dxvk_overlay"))?;
        u.set(this, "TEAR_FREE", u.text("srp_dxvk_tear_free"))?;
        u.set(this, "DEDICATED_GPU", u.text("srp_dxvk_dedicated_gpu"))?;
        u.set(
            this,
            "NAMES",
            u.list(&[
                u.get(this, "OVERLAY")?,
                u.get(this, "TEAR_FREE")?,
                u.get(this, "DEDICATED_GPU")?,
            ]),
        )?;
        u.set(this, "LISTS", Number(1.0))?;
        u.set(this, "PADDING", Number(8.0))?;
        u.set(this, "MARGIN", Number(6.0))?;
        u.set(this, "LAST_ROW", Number(26.0))?;
        u.set(this, "EDGE_LIGHT", Number(5790301.0))?;
        u.set(
            this,
            "EDGE_DARK",
            u.list(&[Number(1710616.0), Number(1250065.0), Number(723723.0)]),
        )?;
        u.set(this, "ARROW_SCALE", Number(1.5))?;
        u.set(
            this,
            "ART_ROOM",
            u.record(&[
                ("left", Number(0.0)),
                ("top", Number(2.0)),
                ("right", Number(0.0)),
                ("bottom", Number(0.0)),
            ]),
        )?;
        u.set(this, "SHADE", Number(10.0))?;
        u.set(this, "SHADE_DOWN", Number(3.0))?;
        u.set(this, "SHADE_ALPHA", Number(0.6))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);

        let mut name: Value;
        let mut control: Value;
        let mut list: Value;
        let mut box_: Value;
        u.set(this, "presetWidth", Number(0.0))?;
        u.set(this, "arrowWidth", Number(0.0))?;
        u.set(this, "arrowRoom", Number(0.0))?;
        u.set(this, "panelWidth", Number(0.0))?;
        u.set(this, "panelHeight", Number(0.0))?;
        u.set(this, "controls", u.record(&[]))?;
        u.set(this, "saved", u.record(&[]))?;
        u.set(this, "running", u.record(&[]))?;
        u.set(this, "panelX", Number(0.0))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "content", content)?;
        u.set(this, "button", u.construct(u.class("SetingsButton")?, &[])?)?;
        u.set(u.get(this, "button")?, "name", u.text("_srp_vulkan"))?;
        u.set(u.get(this, "button")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "button")?, "focusable", Flag(true))?;
        u.set(u.get(this, "button")?, "toggle", Flag(false))?;
        u.set(u.get(this, "button")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "button")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "button")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onPress")?],
        )?;
        u.send(
            u.get(this, "button")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onButtonDown")?,
            ],
        )?;
        u.send(content, "addChild", &[u.get(this, "button")?])?;
        u.set(this, "arrow", u.send(this, "arrowArt", &[])?)?;
        u.set(u.get(this, "arrow")?, "visible", Flag(false))?;
        u.send(content, "addChild", &[u.get(this, "arrow")?])?;
        u.set(this, "panel", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(u.get(this, "panel")?, "name", u.text("_srp_vulkan_panel"))?;
        u.set(u.get(this, "panel")?, "mouseEnabled", Flag(false))?;
        u.set(this, "art", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(u.get(this, "art")?, "name", u.text("_srp_vulkan_frame"))?;
        u.set(
            u.get(this, "art")?,
            "mouseEnabled",
            u.set(u.get(this, "art")?, "mouseChildren", Flag(false))?,
        )?;
        u.set(this, "frame", u.construct(u.class("Shape")?, &[])?)?;
        u.send(u.get(this, "art")?, "addChild", &[u.get(this, "frame")?])?;
        let shade = u.construct(u.class("Sprite")?, &[])?;
        u.set(
            shade,
            "mouseEnabled",
            u.set(shade, "mouseChildren", Flag(false))?,
        )?;
        u.set(this, "shadow", u.construct(u.class("Shape")?, &[])?)?;
        u.send(shade, "addChild", &[u.get(this, "shadow")?])?;
        u.send(u.get(this, "panel")?, "addChild", &[shade])?;
        u.set(this, "hit", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(u.get(this, "hit")?, "name", u.text("_srp_vulkan_hit"))?;
        u.send(u.get(this, "panel")?, "addChild", &[u.get(this, "hit")?])?;
        u.set(this, "body", u.construct(u.class("Sprite")?, &[])?)?;
        u.send(u.get(this, "panel")?, "addChild", &[u.get(this, "body")?])?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(u.class("SrpVulkanOptions")?, &["NAMES", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            name = u.coerce(
                u.at(u.get(u.class("SrpVulkanOptions")?, "NAMES")?, i)?,
                Kind::String,
            );
            if u.compare(
                i,
                u.get(u.class("SrpVulkanOptions")?, "LISTS")?,
                Comparison::Less,
            ) {
                list = u.construct(u.class("DropdownMenuSkinnedLabel")?, &[])?;
                u.send(u.class("SrpRendererChoice")?, "style", &[list])?;
                u.send(
                    list,
                    "addEventListener",
                    &[u.text("listIndexChange"), u.get(this, "onChange")?],
                )?;
                control = list;
            } else {
                box_ = u.construct(u.class("CheckBoxSkinned")?, &[])?;
                u.set(box_, "autoSize", u.text("none"))?;
                u.set(box_, "enableInitCallback", Flag(false))?;
                u.set(box_, "focusable", Flag(true))?;
                u.set(box_, "selected", Flag(false))?;
                u.send(
                    box_,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "SELECT")?,
                        u.get(this, "onChange")?,
                    ],
                )?;
                control = box_;
            }
            u.set(control, "name", u.plus(u.text("_"), name))?;
            u.set(control, "alpha", Number(1.0))?;
            u.send(u.get(this, "body")?, "addChild", &[control])?;
            u.put(u.get(this, "controls")?, name, control)?;
            u.put(
                u.get(this, "saved")?,
                name,
                u.put(u.get(this, "running")?, name, u.text(""))?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }
}

pub mod srp_weapon_preview {
    use super::*;
    pub const SRP_WEAPON_PREVIEW: Panel = Panel {
        name: "SrpWeaponPreview",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("HIP", Kind::Int),
            Field("IRON", Kind::Int),
            Field("RED_DOT", Kind::Int),
            Field("SCOPE", Kind::Int),
            Field("WIDTH", Kind::Number),
            Field("HEIGHT", Kind::Number),
            Field("WORLDS", Kind::Reference),
            Field("SCOPE_WORLD_FOV", Kind::Number),
            Field("ZOOM", Kind::Reference),
            Field("DISTANCES", Kind::Reference),
            Field("TIERS", Kind::Reference),
            Field("LAYERS", Kind::Reference),
            Field("LAYER_WIDTH", Kind::Number),
            Field("LAYER_HEIGHT", Kind::Number),
            Field("WORLD_SIZES", Kind::Reference),
            Field("EDGE", Kind::Uint),
            Method("worldAngle", world_angle),
            Method("scaleOf", scale_of),
            Method("tierOf", tier_of),
            Method("within", within),
            Method("place", place),
        ],
        instance: &[
            Field("pane", Kind::Reference),
            Field("pictures", Kind::Reference),
            Field("next", Kind::Reference),
            Field("view", Kind::Int),
            Field("frame", Kind::Reference),
            Field("drawn", Kind::Reference),
            Read("shown", get_shown),
            Write("shown", set_shown),
            Method("draw", draw),
            Method("show", show),
            Method("release", release),
            Method("letGoAll", let_go_all),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "view")?))))
    }

    fn set_shown(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "view", value)?;
        Ok(Undefined)
    }

    fn world_angle(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let uro_fov = Number(u.number(Value::arg(args, 0)));
        let zoom = Number(u.number(Value::arg(args, 1)));
        Ok(Number(u.number(u.plus(
            Number((65.0) * (u.number(zoom))),
            Number(
                ((u.number(uro_fov)) - (65.0))
                    * (u.number(u.send(
                        u.class("Math")?,
                        "max",
                        &[Number(0.0), Number(((u.number(zoom)) - (0.25)) / (0.75))],
                    )?)),
            ),
        ))))
    }

    fn scale_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let made = Number(u.number(Value::arg(args, 0)));
        let angle = Number(u.number(Value::arg(args, 1)));
        Ok(Number(
            (u.number(u.send(
                u.class("Math")?,
                "tan",
                &[Number(
                    ((u.number(made)) * (u.number(u.get(u.class("Math")?, "PI")?))) / (360.0),
                )],
            )?)) / (u.number(u.send(
                u.class("Math")?,
                "tan",
                &[Number(
                    ((u.number(angle)) * (u.number(u.get(u.class("Math")?, "PI")?))) / (360.0),
                )],
            )?)),
        ))
    }

    fn tier_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let view = Number(f64::from(u.int(Value::arg(args, 0))));
        let angle = Number(u.number(Value::arg(args, 1)));

        let tiers = u.at(u.get(this, "TIERS")?, view)?;
        let mut at = Number(0.0);

        while (u.compare(
            u.plus(at, Number(1.0)),
            u.get(tiers, "length")?,
            Comparison::Less,
        )) && (u.compare(
            u.at(tiers, u.plus(at, Number(1.0)))?,
            Number((u.number(angle)) - (1e-6)),
            Comparison::GreaterEqual,
        )) {
            u.iteration()?;
            at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(at))))
    }

    fn draw(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut hip = Number(u.number(Value::arg(args, 0)));
        let mut sights = Number(u.number(Value::arg(args, 1)));
        let mut scopes = Number(u.number(Value::arg(args, 2)));
        let at_world = Flag(u.truth(Value::arg(args, 3)));
        let distance = Number(u.number(Value::arg(args, 4)));
        let mut uro_fov = Number(u.number(Value::arg(args, 5)));

        let mut one: Value;
        let mut size: Value;

        let d: Value;
        let mut i: Value;
        let t: Value;

        let mut w: Value;
        hip = Number(u.number(u.send(
            u.class("SrpWeaponPreview")?,
            "within",
            &[hip, Number(40.0), Number(100.0), Number(65.0)],
        )?));
        sights = Number(u.number(u.send(
            u.class("SrpWeaponPreview")?,
            "within",
            &[sights, Number(20.0), Number(65.0), Number(32.5)],
        )?));
        scopes = Number(u.number(u.send(
            u.class("SrpWeaponPreview")?,
            "within",
            &[scopes, Number(16.25), Number(32.5), Number(32.5)],
        )?));
        uro_fov = Number(u.number(u.send(
            u.class("SrpWeaponPreview")?,
            "within",
            &[uro_fov, Number(50.0), Number(100.0), Number(65.0)],
        )?));
        let world_at = Number(u.number(u.send(
            u.class("SrpWeaponPreview")?,
            "worldAngle",
            &[
                uro_fov,
                u.at(
                    u.get(u.class("SrpWeaponPreview")?, "ZOOM")?,
                    u.get(this, "view")?,
                )?,
            ],
        )?));
        let held = Number(u.number(if u.truth(at_world) {
            world_at
        } else {
            if u.equals(
                u.get(this, "view")?,
                u.get(u.class("SrpWeaponPreview")?, "SCOPE")?,
            ) {
                scopes
            } else {
                if u.equals(
                    u.get(this, "view")?,
                    u.get(u.class("SrpWeaponPreview")?, "HIP")?,
                ) {
                    hip
                } else {
                    sights
                }
            }
        }));
        let scoped = Flag(u.equals(
            u.get(this, "view")?,
            u.get(u.class("SrpWeaponPreview")?, "SCOPE")?,
        ));
        u.set(this, "drawn", u.list(&[]))?;
        let mut world_fov =
            Number(u.number(u.get(u.class("SrpWeaponPreview")?, "SCOPE_WORLD_FOV")?));
        let mut picture = u.class("SrpPreviewWorldScope")?;
        if !(u.truth(scoped)) {
            {
                let iteration_values = u.get(u.class("SrpWeaponPreview")?, "WORLDS")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    one = u.at(iteration_values, key_of)?;
                    if u.compare(
                        u.at(one, Number(0.0))?,
                        Number((u.number(world_at)) - (1e-6)),
                        Comparison::GreaterEqual,
                    ) {
                        world_fov = Number(u.number(u.at(one, Number(0.0))?));
                        picture = u.at(one, Number(1.0))?;
                    }
                }
            }
        }
        u.set(this, "next", u.list(&[]))?;
        {
            let iteration_values = u.get(u.class("SrpWeaponPreview")?, "WORLD_SIZES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                size = u.at(iteration_values, key_of)?;
                if u.equals(u.at(size, Number(0.0))?, picture) {
                    u.send(
                        u.get(this, "next")?,
                        "push",
                        &[u.list(&[
                            picture,
                            u.at(size, Number(1.0))?,
                            u.at(size, Number(2.0))?,
                            u.send(
                                u.class("SrpWeaponPreview")?,
                                "scaleOf",
                                &[world_fov, world_at],
                            )?,
                            Number(1.0),
                        ])],
                    )?;
                }
            }
        }
        u.send(
            u.get(this, "drawn")?,
            "push",
            &[u.record(&[
                ("held", world_at),
                ("made", world_fov),
                (
                    "scale",
                    u.send(
                        u.class("SrpWeaponPreview")?,
                        "scaleOf",
                        &[world_fov, world_at],
                    )?,
                ),
                ("alpha", Number(1.0)),
            ])],
        )?;
        let tier = Number(f64::from(u.int(u.send(
            u.class("SrpWeaponPreview")?,
            "tierOf",
            &[u.get(this, "view")?, held],
        )?)));
        let made = Number(u.number(u.at(
            u.at(
                u.get(u.class("SrpWeaponPreview")?, "TIERS")?,
                u.get(this, "view")?,
            )?,
            tier,
        )?));
        let rows = u.at(
            u.get(u.class("SrpWeaponPreview")?, "LAYERS")?,
            u.get(this, "view")?,
        )?;
        let wanted = u.list(&[]);
        if u.equals(u.get(rows, "length")?, Number(1.0)) {
            u.send(
                wanted,
                "push",
                &[u.list(&[u.at(u.at(rows, Number(0.0))?, tier)?, Number(1.0)])],
            )?;
        } else {
            d = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    u.at(
                        u.get(u.class("SrpWeaponPreview")?, "DISTANCES")?,
                        Number(0.0),
                    )?,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.at(
                                u.get(u.class("SrpWeaponPreview")?, "DISTANCES")?,
                                Number(
                                    (u.number(u.path(
                                        u.class("SrpWeaponPreview")?,
                                        &["DISTANCES", "length"],
                                    )?)) - (1.0),
                                ),
                            )?,
                            distance,
                        ],
                    )?,
                ],
            )?));
            i = Number(0.0);

            while (u.compare(
                u.plus(i, Number(2.0)),
                u.path(u.class("SrpWeaponPreview")?, &["DISTANCES", "length"])?,
                Comparison::Less,
            )) && (u.compare(
                d,
                u.at(
                    u.get(u.class("SrpWeaponPreview")?, "DISTANCES")?,
                    u.plus(i, Number(1.0)),
                )?,
                Comparison::GreaterEqual,
            )) {
                u.iteration()?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            t = Number(
                ((u.number(d))
                    - (u.number(u.at(u.get(u.class("SrpWeaponPreview")?, "DISTANCES")?, i)?)))
                    / ((u.number(u.at(
                        u.get(u.class("SrpWeaponPreview")?, "DISTANCES")?,
                        u.plus(i, Number(1.0)),
                    )?)) - (u
                        .number(u.at(u.get(u.class("SrpWeaponPreview")?, "DISTANCES")?, i)?))),
            );
            if u.compare(t, Number(1.0), Comparison::GreaterEqual) {
                u.send(
                    wanted,
                    "push",
                    &[u.list(&[
                        u.at(u.at(rows, u.plus(i, Number(1.0)))?, tier)?,
                        Number(1.0),
                    ])],
                )?;
            } else {
                u.send(
                    wanted,
                    "push",
                    &[u.list(&[u.at(u.at(rows, i)?, tier)?, Number(1.0)])],
                )?;
                if u.compare(t, Number(0.0), Comparison::Greater) {
                    u.send(
                        wanted,
                        "push",
                        &[u.list(&[u.at(u.at(rows, u.plus(i, Number(1.0)))?, tier)?, t])],
                    )?;
                }
            }
        }
        let scale =
            Number(u.number(u.send(u.class("SrpWeaponPreview")?, "scaleOf", &[made, held])?));
        {
            let iteration_values = wanted;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                w = u.at(iteration_values, key_of)?;
                u.send(
                    u.get(this, "next")?,
                    "push",
                    &[u.list(&[
                        u.at(w, Number(0.0))?,
                        u.get(u.class("SrpWeaponPreview")?, "LAYER_WIDTH")?,
                        u.get(u.class("SrpWeaponPreview")?, "LAYER_HEIGHT")?,
                        scale,
                        u.at(w, Number(1.0))?,
                    ])],
                )?;
                u.send(
                    u.get(this, "drawn")?,
                    "push",
                    &[u.record(&[
                        ("held", held),
                        ("made", made),
                        ("scale", scale),
                        ("alpha", u.at(w, Number(1.0))?),
                    ])],
                )?;
            }
        }
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "show")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut w: Value;
        let mut picture: Value;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "show")?,
            ],
        )?;
        let keep = u.construct(u.class("Dictionary")?, &[])?;
        {
            let iteration_values = u.get(this, "next")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                w = u.at(iteration_values, key_of)?;
                u.put(keep, u.at(w, Number(0.0))?, Flag(true))?;
            }
        }
        u.send(this, "letGoAll", &[keep])?;
        {
            let iteration_values = u.get(this, "next")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                w = u.at(iteration_values, key_of)?;
                picture = u.at(u.get(this, "pictures")?, u.at(w, Number(0.0))?)?;
                if picture.missing() {
                    picture = u.picture(u.at(w, Number(0.0))?)?;
                    u.put(u.get(this, "pictures")?, u.at(w, Number(0.0))?, picture)?;
                }
                u.send(u.get(this, "pane")?, "addChild", &[picture])?;
                u.send(
                    u.class("SrpWeaponPreview")?,
                    "place",
                    &[
                        picture,
                        u.at(w, Number(1.0))?,
                        u.at(w, Number(2.0))?,
                        u.at(w, Number(3.0))?,
                    ],
                )?;
                u.set(picture, "alpha", u.at(w, Number(4.0))?)?;
            }
        }
        u.set(this, "next", Null)?;
        Ok(Undefined)
    }

    fn release(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "show")?,
            ],
        )?;
        u.set(this, "next", Null)?;
        u.send(
            this,
            "letGoAll",
            &[u.construct(u.class("Dictionary")?, &[])?],
        )?;
        Ok(Undefined)
    }

    fn let_go_all(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let keep = Value::arg(args, 0);

        let mut key: Value;
        let keys = u.list(&[]);
        {
            let iteration_values = u.get(this, "pictures")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = key_of;
                u.send(keys, "push", &[key])?;
            }
        }
        {
            let iteration_values = keys;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.at(iteration_values, key_of)?;
                if !(u.truth(u.at(keep, key)?)) {
                    u.send(
                        u.get(this, "pane")?,
                        "removeChild",
                        &[u.at(u.get(this, "pictures")?, key)?],
                    )?;
                    u.send(u.at(u.get(this, "pictures")?, key)?, "unloadAndStop", &[])?;
                    u.remove(u.get(this, "pictures")?, key)?;
                }
            }
        }
        Ok(Undefined)
    }

    fn within(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let least = Number(u.number(Value::arg(args, 1)));
        let most = Number(u.number(Value::arg(args, 2)));
        let otherwise = Number(u.number(Value::arg(args, 3)));
        Ok(Number(u.number(
            if (u.compare(value, least, Comparison::GreaterEqual))
                && (u.compare(value, most, Comparison::LessEqual))
            {
                value
            } else {
                otherwise
            },
        )))
    }

    fn place(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let picture = Value::arg(args, 0);
        let width = Number(u.number(Value::arg(args, 1)));
        let height = Number(u.number(Value::arg(args, 2)));
        let scale = Number(u.number(Value::arg(args, 3)));

        let fit =
            Number(((u.number(u.get(this, "HEIGHT")?)) / (u.number(height))) * (u.number(scale)));
        u.set(picture, "scaleX", u.set(picture, "scaleY", fit)?)?;
        u.set(
            picture,
            "x",
            Number(
                ((u.number(u.get(this, "WIDTH")?)) - ((u.number(width)) * (u.number(fit)))) / (2.0),
            ),
        )?;
        u.set(
            picture,
            "y",
            Number(
                ((u.number(u.get(this, "HEIGHT")?)) - ((u.number(height)) * (u.number(fit))))
                    / (2.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "IRON", Number(1.0))?;
        u.set(this, "RED_DOT", Number(2.0))?;
        u.set(this, "SCOPE", Number(3.0))?;
        u.set(this, "WIDTH", Number(800.0))?;
        u.set(this, "HEIGHT", Number(450.0))?;
        u.set(
            this,
            "WORLDS",
            u.list(&[
                u.list(&[Number(100.0), u.class("SrpPreviewWorld")?]),
                u.list(&[Number(60.0), u.class("SrpPreviewWorld60")?]),
            ]),
        )?;
        u.set(this, "SCOPE_WORLD_FOV", Number(20.0))?;
        u.set(
            this,
            "ZOOM",
            u.list(&[Number(1.0), Number(0.909), Number(0.8), Number(0.25)]),
        )?;
        u.set(
            this,
            "DISTANCES",
            u.list(&[Number(-20.0), Number(0.0), Number(25.0), Number(50.0)]),
        )?;
        u.set(
            this,
            "TIERS",
            u.list(&[
                u.list(&[Number(100.0), Number(77.5), Number(56.78)]),
                u.list(&[
                    Number(94.8),
                    Number(74.16),
                    Number(55.42),
                    Number(40.11),
                    Number(28.47),
                ]),
                u.list(&[Number(77.7), Number(57.71), Number(41.3), Number(28.91)]),
                u.list(&[Number(32.5), Number(23.06)]),
            ]),
        )?;
        u.set(
            this,
            "LAYERS",
            u.list(&[
                u.list(&[u.list(&[
                    u.class("SrpPreviewHipA")?,
                    u.class("SrpPreviewHipB")?,
                    u.class("SrpPreviewHipC")?,
                ])]),
                u.list(&[
                    u.list(&[
                        u.class("SrpPreviewIronM20A")?,
                        u.class("SrpPreviewIronM20B")?,
                        u.class("SrpPreviewIronM20C")?,
                        u.class("SrpPreviewIronM20D")?,
                        u.class("SrpPreviewIronM20E")?,
                    ]),
                    u.list(&[
                        u.class("SrpPreviewIron0A")?,
                        u.class("SrpPreviewIron0B")?,
                        u.class("SrpPreviewIron0C")?,
                        u.class("SrpPreviewIron0D")?,
                        u.class("SrpPreviewIron0E")?,
                    ]),
                    u.list(&[
                        u.class("SrpPreviewIron25A")?,
                        u.class("SrpPreviewIron25B")?,
                        u.class("SrpPreviewIron25C")?,
                        u.class("SrpPreviewIron25D")?,
                        u.class("SrpPreviewIron25E")?,
                    ]),
                    u.list(&[
                        u.class("SrpPreviewIron50A")?,
                        u.class("SrpPreviewIron50B")?,
                        u.class("SrpPreviewIron50C")?,
                        u.class("SrpPreviewIron50D")?,
                        u.class("SrpPreviewIron50E")?,
                    ]),
                ]),
                u.list(&[
                    u.list(&[
                        u.class("SrpPreviewRedDotM20A")?,
                        u.class("SrpPreviewRedDotM20B")?,
                        u.class("SrpPreviewRedDotM20C")?,
                        u.class("SrpPreviewRedDotM20D")?,
                    ]),
                    u.list(&[
                        u.class("SrpPreviewRedDot0A")?,
                        u.class("SrpPreviewRedDot0B")?,
                        u.class("SrpPreviewRedDot0C")?,
                        u.class("SrpPreviewRedDot0D")?,
                    ]),
                    u.list(&[
                        u.class("SrpPreviewRedDot25A")?,
                        u.class("SrpPreviewRedDot25B")?,
                        u.class("SrpPreviewRedDot25C")?,
                        u.class("SrpPreviewRedDot25D")?,
                    ]),
                    u.list(&[
                        u.class("SrpPreviewRedDot50A")?,
                        u.class("SrpPreviewRedDot50B")?,
                        u.class("SrpPreviewRedDot50C")?,
                        u.class("SrpPreviewRedDot50D")?,
                    ]),
                ]),
                u.list(&[u.list(&[u.class("SrpPreviewScopeA")?, u.class("SrpPreviewScopeB")?])]),
            ]),
        )?;
        u.set(this, "LAYER_WIDTH", Number(1600.0))?;
        u.set(this, "LAYER_HEIGHT", Number(900.0))?;
        u.set(
            this,
            "WORLD_SIZES",
            u.list(&[
                u.list(&[u.class("SrpPreviewWorld")?, Number(2250.0), Number(1266.0)]),
                u.list(&[
                    u.class("SrpPreviewWorld60")?,
                    Number(1920.0),
                    Number(1080.0),
                ]),
                u.list(&[
                    u.class("SrpPreviewWorldScope")?,
                    Number(1440.0),
                    Number(810.0),
                ]),
            ]),
        )?;
        u.set(this, "EDGE", Number(5790301.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "pane", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "pictures", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "view", u.get(u.class("SrpWeaponPreview")?, "IRON")?)?;
        u.set(this, "frame", u.construct(u.class("Shape")?, &[])?)?;
        u.set(this, "drawn", u.list(&[]))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "name", u.text("_srp_weapon_preview"))?;
        u.send(this, "addChild", &[u.get(this, "pane")?])?;
        let clip = u.construct(u.class("Shape")?, &[])?;
        u.send(u.get(clip, "graphics")?, "beginFill", &[Number(0.0)])?;
        u.send(
            u.get(clip, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("SrpWeaponPreview")?, "WIDTH")?,
                u.get(u.class("SrpWeaponPreview")?, "HEIGHT")?,
            ],
        )?;
        u.send(u.get(clip, "graphics")?, "endFill", &[])?;
        u.send(this, "addChild", &[clip])?;
        u.set(u.get(this, "pane")?, "mask", clip)?;
        u.send(
            u.path(this, &["frame", "graphics"])?,
            "lineStyle",
            &[Number(1.0), u.get(u.class("SrpWeaponPreview")?, "EDGE")?],
        )?;
        u.send(
            u.path(this, &["frame", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                Number((u.number(u.get(u.class("SrpWeaponPreview")?, "WIDTH")?)) - (1.0)),
                Number((u.number(u.get(u.class("SrpWeaponPreview")?, "HEIGHT")?)) - (1.0)),
            ],
        )?;
        u.send(this, "addChild", &[u.get(this, "frame")?])?;
        Ok(Undefined)
    }
}

pub mod srp_weapon_view {
    use super::*;
    pub const SRP_WEAPON_VIEW: Panel = Panel {
        name: "SrpWeaponView",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("NAME", Kind::String),
            Field("BUTTON", Kind::String),
            Field("HIP", Kind::String),
            Field("SIGHTS", Kind::String),
            Field("SCOPES", Kind::String),
            Field("DISTANCE", Kind::String),
            Field("WORLD", Kind::String),
            Field("TEXTS", Kind::String),
            Field("SLIDERS", Kind::Reference),
            Field("ANGLES", Kind::Reference),
            Field("FRAME", Kind::Int),
            Field("GREYED", Kind::Number),
            Field("SNAP", Kind::Reference),
            Field("DEFAULTS", Kind::Reference),
            Field("VALUE_MARGIN", Kind::Number),
            Field("SAMPLES", Kind::Reference),
            Field("BUTTON_WIDTH", Kind::Number),
            Field("FRAME_LEFT", Kind::Number),
            Field("FRAME_RIGHT", Kind::Number),
            Field("FRAME_TOP", Kind::Number),
            Field("FRAME_BOTTOM", Kind::Number),
            Field("ART_INSIDE_END", Kind::Number),
            Field("TITLE_Y", Kind::Number),
            Field("CLOSE_RIGHT", Kind::Number),
            Field("CLOSE_SCALE", Kind::Number),
            Field("SIDE", Kind::Number),
            Field("SPACE", Kind::Number),
            Field("INSIDE", Kind::Number),
            Field("MARGIN", Kind::Number),
            Field("COLUMN_GAP", Kind::Number),
            Field("ROW_GAP", Kind::Number),
            Field("TAB_HEIGHT", Kind::Number),
            Field("BUTTON_GAP", Kind::Number),
            Field("BOX_ROW", Kind::Number),
            Method("owns", owns),
            Method("fit", fit),
        ],
        instance: &[
            Field("button", Kind::Reference),
            Field("sliders", Kind::Reference),
            Field("box", Kind::Reference),
            Field("note", Kind::Reference),
            Field("preview", Kind::Reference),
            Field("tabs", Kind::Reference),
            Field("worldFov", Kind::Reference),
            Field("resetButton", Kind::Reference),
            Field("applyButton", Kind::Reference),
            Field("closeButton2", Kind::Reference),
            Field("applyFrom", Kind::Reference),
            Field("closeFrom", Kind::Reference),
            Field("applied", Kind::Reference),
            Field("defaultText", Kind::String),
            Field("closeText", Kind::String),
            Field("content", Kind::Reference),
            Field("backdrop", Kind::Reference),
            Field("panel", Kind::Reference),
            Field("frame", Kind::Reference),
            Field("titleField", Kind::Reference),
            Field("closeButton", Kind::Reference),
            Field("title", Kind::String),
            Field("unit", Kind::String),
            Field("saved", Kind::Reference),
            Field("units", Kind::Reference),
            Field("savedWorld", Kind::String),
            Field("look", Kind::Reference),
            Method("pick", pick),
            Method("onTab", on_tab),
            Method("refresh", refresh),
            Method("changed", changed),
            Method("onApply", on_apply),
            Read("controls", get_controls),
            Read("open", get_open),
            Method("place", place),
            Method("answerTexts", answer_texts),
            Method("answerSlider", answer_slider),
            Method("answerCheck", answer_check),
            Method("layout", layout),
            Method("pending", pending),
            Method("save", save),
            Method("send", send),
            Method("revert", revert),
            Method("close", close),
            Method("onOpen", on_open),
            Method("onDefault", on_default),
            Method("made", made),
            Method("onClose", on_close),
            Method("onBackdrop", on_backdrop),
            Method("onResize", on_resize),
            Method("build", build),
            Method("drawFrame", draw_frame),
            Method("text", text),
            Method("state", state),
            Method("steps", steps),
            Method("show", show),
            Method("centimetres", centimetres),
            Method("withUnit", with_unit),
            Method("samples", samples),
            Method("fitValues", fit_values),
            Method("grey", grey),
            Read("ready", get_ready),
            Method("shown", shown),
        ],
        start: Some(init_shared),
        create: Some(build_2),
    };

    fn pick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut view = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.compare(view, Number(0.0), Comparison::Less) {
            view = Number(f64::from(u.int(
                if (u.equals(u.path(this, &["preview", "shown"])?, Number(3.0)))
                    || (u.equals(u.path(this, &["preview", "shown"])?, Number(0.0)))
                {
                    Number(1.0)
                } else {
                    u.path(this, &["preview", "shown"])?
                },
            )));
        }
        u.set(u.get(this, "preview")?, "shown", view)?;
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn on_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            this,
            "pick",
            &[u.send(
                u.get(this, "tabs")?,
                "indexOf",
                &[u.get(event, "currentTarget")?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn refresh(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut view = Number(0.0);
        while u.compare(view, u.path(this, &["tabs", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(u.get(this, "tabs")?, view)?,
                "selected",
                Flag(u.equals(view, u.path(this, &["preview", "shown"])?)),
            )?;
            view = Number(f64::from(u.int(Number((u.number(view)) + 1.0))));
        }
        let uro = Number(u.number(if !u.get(this, "worldFov")?.missing() {
            Number(u.number(u.send(this, "worldFov", &[])?))
        } else {
            Number(65.0)
        }));
        if u.truth(u.get(this, "open")?) {
            u.send(
                u.get(this, "preview")?,
                "draw",
                &[
                    u.get(
                        u.at(
                            u.get(this, "sliders")?,
                            u.get(u.class("SrpWeaponView")?, "HIP")?,
                        )?,
                        "selectedIndex",
                    )?,
                    u.get(
                        u.at(
                            u.get(this, "sliders")?,
                            u.get(u.class("SrpWeaponView")?, "SIGHTS")?,
                        )?,
                        "selectedIndex",
                    )?,
                    u.get(
                        u.at(
                            u.get(this, "sliders")?,
                            u.get(u.class("SrpWeaponView")?, "SCOPES")?,
                        )?,
                        "selectedIndex",
                    )?,
                    u.path(this, &["box", "selected"])?,
                    u.get(
                        u.at(
                            u.get(this, "sliders")?,
                            u.get(u.class("SrpWeaponView")?, "DISTANCE")?,
                        )?,
                        "selectedIndex",
                    )?,
                    if u.compare(uro, Number(0.0), Comparison::Greater) {
                        uro
                    } else {
                        Number(65.0)
                    },
                ],
            )?;
        }
        if !u.get(this, "applyButton")?.missing() {
            u.set(
                u.get(this, "applyButton")?,
                "enabled",
                u.send(this, "changed", &[])?,
            )?;
        }
        Ok(Undefined)
    }

    fn changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut control: Value;
        {
            let iteration_values = u.get(this, "controls")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                control = u.at(iteration_values, key_of)?;
                if u.truth(u.send(this, "pending", &[control])?) {
                    return Ok(Flag(true));
                }
            }
        }
        Ok(Flag(false))
    }

    fn on_apply(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "send", &[])?;
        if !u.get(this, "applied")?.missing() {
            u.send(this, "applied", &[])?;
        }
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn owns(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.compare(
            u.send(u.get(this, "SLIDERS")?, "indexOf", &[name])?,
            Number(0.0),
            Comparison::GreaterEqual,
        )))
    }

    fn get_controls(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let out = u.list(&[u.get(this, "box")?]);
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(out, "push", &[u.at(u.get(this, "sliders")?, key)?])?;
            }
        }
        Ok(out)
    }

    fn get_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "visible")?)))
    }

    fn place(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        u.send(this, "close", &[])?;
        u.send(
            u.get(this, "content")?,
            "setChildIndex",
            &[
                u.get(this, "button")?,
                Number((u.number(u.path(this, &["content", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(this, "shown", &[])?;
        if u.equals(
            u.path(this, &["content", "currentFrame"])?,
            u.get(u.class("SrpWeaponView")?, "FRAME")?,
        ) {
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpWeaponView")?, "TEXTS")?, Null],
            )?;
            u.send(
                u.class("SrpExe")?,
                "call",
                &[u.get(u.class("SrpWeaponView")?, "WORLD")?, Null],
            )?;
            {
                let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                    u.send(u.class("SrpExe")?, "call", &[key, Null])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn answer_texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        if (u.compare(u.get(values, "length")?, Number(2.0), Comparison::Less))
            || (u.equals(u.string(u.at(values, Number(0.0))?), u.text("")))
        {
            return Ok(Undefined);
        }
        u.set(this, "title", u.string(u.at(values, Number(0.0))?))?;
        u.set(u.get(this, "button")?, "label", u.get(this, "title")?)?;
        u.set(
            u.get(this, "note")?,
            "text",
            u.string(u.at(values, Number(1.0))?),
        )?;
        if (u.compare(
            u.get(values, "length")?,
            Number(3.0),
            Comparison::GreaterEqual,
        )) && (u.compare(
            u.send(
                u.string(u.at(values, Number(2.0))?),
                "indexOf",
                &[u.text("%1$s")],
            )?,
            Number(0.0),
            Comparison::GreaterEqual,
        )) {
            u.set(this, "unit", u.string(u.at(values, Number(2.0))?))?;
        }
        let mut view = Number(0.0);
        while (u.compare(view, u.path(this, &["tabs", "length"])?, Comparison::Less))
            && (u.compare(
                u.plus(Number(3.0), view),
                u.get(values, "length")?,
                Comparison::Less,
            ))
        {
            u.iteration()?;
            u.set(
                u.at(u.get(this, "tabs")?, view)?,
                "label",
                u.string(u.at(values, u.plus(Number(3.0), view))?),
            )?;
            view = Number(f64::from(u.int(Number((u.number(view)) + 1.0))));
        }
        if u.compare(
            u.get(values, "length")?,
            Number(9.0),
            Comparison::GreaterEqual,
        ) {
            u.set(this, "defaultText", u.string(u.at(values, Number(7.0))?))?;
            u.set(this, "closeText", u.string(u.at(values, Number(8.0))?))?;
        }
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn answer_slider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        if (u.compare(u.get(values, "length")?, Number(6.0), Comparison::Less))
            || (!(u.truth(u.send(
                u.class("SrpWeaponView")?,
                "owns",
                &[u.at(values, Number(0.0))?],
            )?)))
        {
            return Ok(Undefined);
        }
        let key = u.coerce(u.at(values, Number(0.0))?, Kind::String);
        let unit = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(values, Number(5.0))?)))),
        ));
        let least = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(values, Number(3.0))?)))),
        ));
        let most = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(values, Number(4.0))?)))),
        ));
        let value = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(values, Number(2.0))?)))),
        ));
        if (((!(u.compare(unit, Number(0.0), Comparison::Greater)))
            || (!(u.compare(most, least, Comparison::Greater))))
            || (u.compare(value, least, Comparison::Less)))
            || (u.compare(value, most, Comparison::Greater))
        {
            return Ok(Undefined);
        }
        let slider = u.at(u.get(this, "sliders")?, key)?;
        let label = u.coerce(u.at(values, Number(1.0))?, Kind::String);
        u.set(
            slider,
            "label",
            if (u.compare(u.get(label, "length")?, Number(0.0), Comparison::Greater))
                && (!u.equals(
                    u.send(
                        label,
                        "charAt",
                        &[Number((u.number(u.get(label, "length")?)) - (1.0))],
                    )?,
                    u.text(":"),
                ))
            {
                u.plus(label, u.text(":"))
            } else {
                label
            },
        )?;
        u.set(
            slider,
            "dataProvider",
            u.record(&[
                ("minimum", Number((u.number(least)) / (u.number(unit)))),
                ("maximum", Number((u.number(most)) / (u.number(unit)))),
                (
                    "snapInterval",
                    u.at(u.get(u.class("SrpWeaponView")?, "SNAP")?, key)?,
                ),
            ]),
        )?;
        u.put(u.get(this, "units")?, key, unit)?;
        u.put(
            u.get(this, "saved")?,
            key,
            Number((u.number(value)) / (u.number(unit))),
        )?;
        u.send(this, "show", &[slider, u.at(u.get(this, "saved")?, key)?])?;
        u.send(this, "grey", &[])?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn answer_check(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if (u.compare(u.get(values, "length")?, Number(2.0), Comparison::Less))
            || ((!u.equals(u.at(values, Number(1.0))?, u.text("1")))
                && (!u.equals(u.at(values, Number(1.0))?, u.text("0"))))
        {
            return Ok(Undefined);
        }
        u.set(u.get(this, "box")?, "label", u.at(values, Number(0.0))?)?;
        u.set(this, "savedWorld", u.at(values, Number(1.0))?)?;
        u.set(
            u.get(this, "box")?,
            "selected",
            Flag(u.equals(u.get(this, "savedWorld")?, u.text("1"))),
        )?;
        u.send(this, "grey", &[])?;
        u.send(this, "shown", &[])?;
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let look = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        u.set(this, "look", look)?;
        u.set(
            u.get(this, "button")?,
            "x",
            u.send(u.class("Math")?, "round", &[x])?,
        )?;
        u.set(
            u.get(this, "button")?,
            "y",
            u.send(u.class("Math")?, "round", &[y])?,
        )?;
        u.set(
            u.get(this, "button")?,
            "width",
            u.get(u.class("SrpWeaponView")?, "BUTTON_WIDTH")?,
        )?;
        u.send(u.get(this, "button")?, "validateNow", &[])?;
        if (!u.path(this, &["button", "textField"])?.missing())
            && (u.compare(
                u.plus(
                    u.path(this, &["button", "textField", "textWidth"])?,
                    Number(16.0),
                ),
                Number(
                    (u.number(u.path(this, &["button", "textField", "width"])?))
                        * (u.number(u.path(this, &["button", "scaleX"])?)),
                ),
                Comparison::Greater,
            ))
        {
            u.set(
                u.get(this, "button")?,
                "width",
                Number(
                    (u.number(u.add(&[
                        u.get(u.class("SrpWeaponView")?, "BUTTON_WIDTH")?,
                        u.path(this, &["button", "textField", "textWidth"])?,
                        Number(16.0),
                    ]))) - ((u.number(u.path(this, &["button", "textField", "width"])?))
                        * (u.number(u.path(this, &["button", "scaleX"])?))),
                ),
            )?;
            u.send(u.get(this, "button")?, "validateNow", &[])?;
        }
        if u.truth(u.get(this, "open")?) {
            u.send(this, "build", &[])?;
        }
        Ok(Undefined)
    }

    fn pending(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let mut key: Value;
        if u.equals(control, u.get(this, "box")?) {
            return Ok(Flag(u.truth({
                let test = Flag(!u.equals(u.get(this, "savedWorld")?, u.text("")));
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.equals(u.send(this, "state", &[])?, u.get(this, "savedWorld")?))
                }
            })));
        }
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if u.equals(control, u.at(u.get(this, "sliders")?, key)?) {
                    return Ok(Flag(u.truth({
                        let test = Flag(!u.at(u.get(this, "saved")?, key)?.missing());
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(!u.equals(
                                u.send(this, "steps", &[key])?,
                                u.send(
                                    u.class("Math")?,
                                    "round",
                                    &[Number(
                                        (u.number(u.at(u.get(this, "saved")?, key)?))
                                            * (u.number(u.at(u.get(this, "units")?, key)?)),
                                    )],
                                )?,
                            ))
                        }
                    })));
                }
            }
        }
        Ok(Flag(false))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "send", &[])?;
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn send(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let mut call: Value;
        let calls = u.list(&[]);
        if u.truth(u.send(this, "pending", &[u.get(this, "box")?])?) {
            u.set(this, "savedWorld", u.send(this, "state", &[])?)?;
            u.send(
                calls,
                "push",
                &[u.list(&[
                    u.get(u.class("SrpWeaponView")?, "WORLD")?,
                    u.get(this, "savedWorld")?,
                ])],
            )?;
        }
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if u.truth(u.send(this, "pending", &[u.at(u.get(this, "sliders")?, key)?])?) {
                    u.put(
                        u.get(this, "saved")?,
                        key,
                        Number(
                            (u.number(u.send(this, "steps", &[key])?))
                                / (u.number(u.at(u.get(this, "units")?, key)?)),
                        ),
                    )?;
                    u.send(
                        calls,
                        "push",
                        &[u.list(&[key, u.string(u.send(this, "steps", &[key])?)])],
                    )?;
                }
            }
        }
        {
            let iteration_values = calls;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                call = u.at(iteration_values, key_of)?;
                u.send(
                    u.class("SrpExe")?,
                    "call",
                    &[u.at(call, Number(0.0))?, u.at(call, Number(1.0))?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        if !u.equals(u.get(this, "savedWorld")?, u.text("")) {
            u.set(
                u.get(this, "box")?,
                "selected",
                Flag(u.equals(u.get(this, "savedWorld")?, u.text("1"))),
            )?;
        }
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if !u.at(u.get(this, "saved")?, key)?.missing() {
                    u.send(
                        this,
                        "show",
                        &[
                            u.at(u.get(this, "sliders")?, key)?,
                            u.at(u.get(this, "saved")?, key)?,
                        ],
                    )?;
                }
            }
        }
        u.send(this, "grey", &[])?;
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "open")?)) {
            return Ok(Flag(false));
        }
        u.set(this, "visible", Flag(false))?;
        u.send(u.get(this, "preview")?, "release", &[])?;
        if !u.get(this, "stage")?.missing() {
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "RESIZE")?,
                    u.get(this, "onResize")?,
                ],
            )?;
        }
        Ok(Flag(true))
    }

    fn on_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.get(this, "stage")?.missing()) || (!(u.truth(u.get(this, "ready")?))) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "parent")?,
            "setChildIndex",
            &[
                this,
                Number((u.number(u.path(this, &["parent", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.set(this, "visible", Flag(true))?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onResize")?,
            ],
        )?;
        u.send(this, "build", &[])?;
        Ok(Undefined)
    }

    fn on_default(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let mut slider: Value;
        if u.truth(u.path(this, &["box", "selected"])?) {
            u.set(u.get(this, "box")?, "selected", Flag(false))?;
        }
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                slider = u.at(u.get(this, "sliders")?, key)?;
                if !u.equals(
                    u.get(slider, "selectedIndex")?,
                    u.at(u.get(u.class("SrpWeaponView")?, "DEFAULTS")?, key)?,
                ) {
                    u.set(
                        u.get(slider, "slider")?,
                        "value",
                        u.at(u.get(u.class("SrpWeaponView")?, "DEFAULTS")?, key)?,
                    )?;
                }
            }
        }
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn made(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = Value::arg(args, 0);
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        let click = Value::arg(args, 2);

        let kind = u.cast(u.get(source, "constructor")?, u.class("Class")?);
        let button = u.cast(
            u.construct(kind, &[])?,
            u.class("scaleform.clik.controls.Button")?,
        );
        u.set(button, "name", name)?;
        u.send(button, "addEventListener", &[u.text("buttonClick"), click])?;
        u.send(u.get(this, "panel")?, "addChild", &[button])?;
        Ok(button)
    }

    fn fit(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        let width = Number(u.number(Value::arg(args, 1)));
        u.set(button, "width", width)?;
        u.send(button, "validateNow", &[])?;
        if (!u.get(button, "textField")?.missing())
            && (u.compare(
                u.plus(u.path(button, &["textField", "textWidth"])?, Number(16.0)),
                Number(
                    (u.number(u.path(button, &["textField", "width"])?))
                        * (u.number(u.get(button, "scaleX")?)),
                ),
                Comparison::Greater,
            ))
        {
            u.set(
                button,
                "width",
                Number(
                    (u.number(u.add(&[
                        width,
                        u.path(button, &["textField", "textWidth"])?,
                        Number(16.0),
                    ]))) - ((u.number(u.path(button, &["textField", "width"])?))
                        * (u.number(u.get(button, "scaleX")?))),
                ),
            )?;
            u.send(button, "validateNow", &[])?;
        }
        Ok(Undefined)
    }

    fn on_close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn on_backdrop(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(u.get(event, "target")?, u.get(this, "backdrop")?) {
            u.send(this, "close", &[])?;
        }
        Ok(Undefined)
    }

    fn on_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "build", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let mut slider: Value;

        let from = u.send(
            u.get(this, "parent")?,
            "globalToLocal",
            &[u.construct(u.class("Point")?, &[Number(0.0), Number(0.0)])?],
        )?;
        let to = u.send(
            u.get(this, "parent")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[
                    u.path(this, &["stage", "stageWidth"])?,
                    u.path(this, &["stage", "stageHeight"])?,
                ],
            )?],
        )?;
        let screen_width = Number((u.number(u.get(to, "x")?)) - (u.number(u.get(from, "x")?)));
        let screen_height = Number((u.number(u.get(to, "y")?)) - (u.number(u.get(from, "y")?)));
        let g = u.path(this, &["backdrop", "graphics"])?;
        u.send(g, "clear", &[])?;
        u.send(g, "beginFill", &[Number(0.0), Number(0.6)])?;
        u.send(
            g,
            "drawRect",
            &[
                u.get(from, "x")?,
                u.get(from, "y")?,
                screen_width,
                screen_height,
            ],
        )?;
        u.send(g, "endFill", &[])?;
        let mut left = Number(u.number(u.plus(
            u.get(u.class("SrpWeaponView")?, "FRAME_LEFT")?,
            u.get(u.class("SrpWeaponView")?, "SIDE")?,
        )));
        let top = Number(u.number(u.plus(
            u.get(u.class("SrpWeaponView")?, "FRAME_TOP")?,
            u.get(u.class("SrpWeaponView")?, "SPACE")?,
        )));
        let mut at = Number(u.number(top));
        let mut tabs_width = Number(0.0);
        let mut view = Number(0.0);
        while u.compare(view, u.path(this, &["tabs", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.send(u.at(u.get(this, "tabs")?, view)?, "validateNow", &[])?;
            tabs_width = Number(u.number(u.plus(
                tabs_width,
                u.get(u.at(u.get(this, "tabs")?, view)?, "width")?,
            )));
            view = Number(f64::from(u.int(Number((u.number(view)) + 1.0))));
        }
        let mut tab_x = Number(u.number(u.plus(
            left,
            u.send(
                u.class("Math")?,
                "round",
                &[Number(((800.0) - (u.number(tabs_width))) / (2.0))],
            )?,
        )));
        view = Number(0.0);
        while u.compare(view, u.path(this, &["tabs", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.set(u.at(u.get(this, "tabs")?, view)?, "x", tab_x)?;
            u.set(u.at(u.get(this, "tabs")?, view)?, "y", at)?;
            tab_x =
                Number(u.number(u.plus(tab_x, u.get(u.at(u.get(this, "tabs")?, view)?, "width")?)));
            view = Number(f64::from(u.int(Number((u.number(view)) + 1.0))));
        }
        at = Number(u.number(u.plus(
            at,
            u.plus(u.get(u.class("SrpWeaponView")?, "TAB_HEIGHT")?, Number(4.0)),
        )));
        u.set(u.get(this, "preview")?, "x", left)?;
        u.set(u.get(this, "preview")?, "y", at)?;
        let preview_bottom = Number(u.number(u.plus(at, Number(450.0))));
        left = Number(u.number(u.plus(
            left,
            u.plus(
                Number(800.0),
                u.get(u.class("SrpWeaponView")?, "COLUMN_GAP")?,
            ),
        )));
        at = Number((u.number(u.path(this, &["preview", "y"])?)) - (2.0));
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                slider = u.at(u.get(this, "sliders")?, key)?;
                if u.equals(key, u.get(u.class("SrpWeaponView")?, "DISTANCE")?) {
                    u.set(u.get(this, "box")?, "x", u.plus(left, Number(6.0)))?;
                    u.set(u.get(this, "box")?, "y", at)?;
                    at = Number(u.number(u.plus(at, u.get(u.class("SrpWeaponView")?, "BOX_ROW")?)));
                }
                if !u.get(this, "look")?.missing() {
                    u.send(
                        u.class("SrpLanguage")?,
                        "restyle",
                        &[u.get(slider, "textField")?, u.get(this, "look")?],
                    )?;
                }
                u.set(slider, "x", left)?;
                u.set(
                    slider,
                    "y",
                    Number((u.number(at)) - (u.number(u.path(slider, &["textField", "y"])?))),
                )?;
                at = Number(u.number(u.add(&[
                    u.get(slider, "y")?,
                    u.path(slider, &["slider", "y"])?,
                    u.path(slider, &["slider", "height"])?,
                    u.get(u.class("SrpWeaponView")?, "ROW_GAP")?,
                ])));
            }
        }
        u.send(this, "fitValues", &[])?;
        u.send(this, "centimetres", &[])?;
        u.send(this, "refresh", &[])?;
        u.set(
            u.get(this, "note")?,
            "defaultTextFormat",
            u.send(
                u.class("SrpLanguage")?,
                "noteFormat",
                &[u.get(this, "content")?],
            )?,
        )?;
        u.send(
            u.get(this, "note")?,
            "setTextFormat",
            &[u.path(this, &["note", "defaultTextFormat"])?],
        )?;
        u.set(u.get(this, "note")?, "embedFonts", Flag(true))?;
        u.set(u.get(this, "note")?, "x", left)?;
        u.set(
            u.get(this, "note")?,
            "width",
            u.get(u.class("SrpWeaponView")?, "INSIDE")?,
        )?;
        u.set(
            u.get(this, "note")?,
            "y",
            u.plus(
                Number((u.number(at)) - (u.number(u.get(u.class("SrpWeaponView")?, "ROW_GAP")?))),
                Number(2.0),
            ),
        )?;
        at = Number(u.number(u.add(&[
            u.path(this, &["note", "y"])?,
            u.path(this, &["note", "textHeight"])?,
            Number(4.0),
            u.get(u.class("SrpWeaponView")?, "ROW_GAP")?,
        ])));
        u.set(
            u.get(this, "resetButton")?,
            "label",
            u.get(this, "defaultText")?,
        )?;
        u.set(u.get(this, "resetButton")?, "alpha", Number(1.0))?;
        u.set(u.get(this, "resetButton")?, "x", left)?;
        u.set(u.get(this, "resetButton")?, "y", at)?;
        u.send(
            u.class("SrpWeaponView")?,
            "fit",
            &[
                u.get(this, "resetButton")?,
                u.get(u.class("SrpWeaponView")?, "BUTTON_WIDTH")?,
            ],
        )?;
        at = Number(u.number(u.add(&[
            u.path(this, &["resetButton", "y"])?,
            u.path(this, &["resetButton", "height"])?,
            u.get(u.class("SrpWeaponView")?, "BUTTON_GAP")?,
        ])));
        if ((u.get(this, "applyButton")?.missing()) && (!u.get(this, "applyFrom")?.missing()))
            && (!u.send(this, "applyFrom", &[])?.missing())
        {
            u.set(
                this,
                "applyButton",
                u.send(
                    this,
                    "made",
                    &[
                        u.send(this, "applyFrom", &[])?,
                        u.plus(u.get(u.class("SrpWeaponView")?, "NAME")?, u.text("_apply")),
                        u.get(this, "onApply")?,
                    ],
                )?,
            )?;
        }
        if ((u.get(this, "closeButton2")?.missing()) && (!u.get(this, "closeFrom")?.missing()))
            && (!u.send(this, "closeFrom", &[])?.missing())
        {
            u.set(
                this,
                "closeButton2",
                u.send(
                    this,
                    "made",
                    &[
                        u.send(this, "closeFrom", &[])?,
                        u.plus(
                            u.get(u.class("SrpWeaponView")?, "NAME")?,
                            u.text("_close_button"),
                        ),
                        u.get(this, "onClose")?,
                    ],
                )?,
            )?;
        }
        let mut row_x = Number(u.number(left));
        let mut row_bottom = Number(u.number(at));
        if !u.get(this, "applyButton")?.missing() {
            u.set(
                u.get(this, "applyButton")?,
                "label",
                u.get(
                    u.cast(
                        u.send(this, "applyFrom", &[])?,
                        u.class("scaleform.clik.controls.Button")?,
                    ),
                    "label",
                )?,
            )?;
            u.set(u.get(this, "applyButton")?, "alpha", Number(1.0))?;
            u.set(u.get(this, "applyButton")?, "x", row_x)?;
            u.set(u.get(this, "applyButton")?, "y", at)?;
            u.send(
                u.class("SrpWeaponView")?,
                "fit",
                &[
                    u.get(this, "applyButton")?,
                    u.get(
                        u.cast(
                            u.send(this, "applyFrom", &[])?,
                            u.class("scaleform.clik.controls.Button")?,
                        ),
                        "width",
                    )?,
                ],
            )?;
            u.set(
                u.get(this, "applyButton")?,
                "enabled",
                u.send(this, "changed", &[])?,
            )?;
            row_x = Number(u.number(u.plus(
                row_x,
                u.plus(
                    u.path(this, &["applyButton", "width"])?,
                    u.get(u.class("SrpWeaponView")?, "BUTTON_GAP")?,
                ),
            )));
            row_bottom = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    row_bottom,
                    u.plus(
                        u.path(this, &["applyButton", "y"])?,
                        u.path(this, &["applyButton", "height"])?,
                    ),
                ],
            )?));
        }
        if !u.get(this, "closeButton2")?.missing() {
            u.set(
                u.get(this, "closeButton2")?,
                "label",
                u.get(this, "closeText")?,
            )?;
            u.set(u.get(this, "closeButton2")?, "alpha", Number(1.0))?;
            u.set(u.get(this, "closeButton2")?, "x", row_x)?;
            u.set(u.get(this, "closeButton2")?, "y", at)?;
            u.send(
                u.class("SrpWeaponView")?,
                "fit",
                &[
                    u.get(this, "closeButton2")?,
                    u.get(
                        u.cast(
                            u.send(this, "closeFrom", &[])?,
                            u.class("scaleform.clik.controls.Button")?,
                        ),
                        "width",
                    )?,
                ],
            )?;
            row_bottom = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    row_bottom,
                    u.plus(
                        u.path(this, &["closeButton2", "y"])?,
                        u.path(this, &["closeButton2", "height"])?,
                    ),
                ],
            )?));
        }
        at = Number(u.number(row_bottom));
        at = Number(u.number(u.send(u.class("Math")?, "max", &[at, preview_bottom])?));
        let w = Number(u.number(u.add(&[
            u.get(u.class("SrpWeaponView")?, "FRAME_LEFT")?,
            u.get(u.class("SrpWeaponView")?, "FRAME_RIGHT")?,
            Number((2.0) * (u.number(u.get(u.class("SrpWeaponView")?, "SIDE")?))),
            Number(800.0),
            u.get(u.class("SrpWeaponView")?, "COLUMN_GAP")?,
            u.get(u.class("SrpWeaponView")?, "INSIDE")?,
        ])));
        let h = Number(u.number(u.add(&[
            at,
            u.get(u.class("SrpWeaponView")?, "SPACE")?,
            u.get(u.class("SrpWeaponView")?, "FRAME_BOTTOM")?,
        ])));
        u.send(this, "drawFrame", &[w, h])?;
        u.set(u.get(this, "titleField")?, "text", u.get(this, "title")?)?;
        u.set(
            u.get(this, "titleField")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    ((u.number(w)) - (u.number(u.path(this, &["titleField", "width"])?))) / (2.0),
                )],
            )?,
        )?;
        u.set(
            u.get(this, "titleField")?,
            "y",
            u.get(u.class("SrpWeaponView")?, "TITLE_Y")?,
        )?;
        u.set(
            u.get(this, "closeButton")?,
            "x",
            Number((u.number(w)) - (u.number(u.get(u.class("SrpWeaponView")?, "CLOSE_RIGHT")?))),
        )?;
        u.set(
            u.get(this, "closeButton")?,
            "y",
            u.get(u.class("SrpWeaponView")?, "TITLE_Y")?,
        )?;
        let scale = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(1.0),
                Number(
                    ((u.number(screen_width))
                        - ((2.0) * (u.number(u.get(u.class("SrpWeaponView")?, "MARGIN")?))))
                        / (u.number(w)),
                ),
                Number(
                    ((u.number(screen_height))
                        - ((2.0) * (u.number(u.get(u.class("SrpWeaponView")?, "MARGIN")?))))
                        / (u.number(h)),
                ),
            ],
        )?));
        u.set(
            u.get(this, "panel")?,
            "scaleX",
            u.set(u.get(this, "panel")?, "scaleY", scale)?,
        )?;
        u.set(
            u.get(this, "panel")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    u.get(from, "x")?,
                    Number(
                        ((u.number(screen_width)) - ((u.number(w)) * (u.number(scale)))) / (2.0),
                    ),
                )],
            )?,
        )?;
        u.set(
            u.get(this, "panel")?,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    u.get(from, "y")?,
                    Number(
                        ((u.number(screen_height)) - ((u.number(h)) * (u.number(scale)))) / (2.0),
                    ),
                )],
            )?,
        )?;
        Ok(Undefined)
    }

    fn draw_frame(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(u.number(Value::arg(args, 0)));
        let h = Number(u.number(Value::arg(args, 1)));

        let mut j: Value;
        let mut sx: Value;
        let mut sy: Value;
        let mut m: Value;
        let art = u.construct(u.class("SrpSettingsGround")?, &[])?;
        let g = u.path(this, &["frame", "graphics"])?;
        u.send(g, "clear", &[])?;
        let xs = u.list(&[
            Number(0.0),
            u.get(u.class("SrpWeaponView")?, "FRAME_LEFT")?,
            Number(
                (u.number(u.get(art, "width")?))
                    - (u.number(u.get(u.class("SrpWeaponView")?, "FRAME_RIGHT")?)),
            ),
            u.get(art, "width")?,
        ]);
        let ys = u.list(&[
            u.list(&[Number(0.0), u.get(u.class("SrpWeaponView")?, "FRAME_TOP")?]),
            u.list(&[
                u.get(u.class("SrpWeaponView")?, "FRAME_TOP")?,
                u.get(u.class("SrpWeaponView")?, "ART_INSIDE_END")?,
            ]),
            u.list(&[
                Number(
                    (u.number(u.get(art, "height")?))
                        - (u.number(u.get(u.class("SrpWeaponView")?, "FRAME_BOTTOM")?)),
                ),
                u.get(art, "height")?,
            ]),
        ]);
        let tx = u.list(&[
            Number(0.0),
            u.get(u.class("SrpWeaponView")?, "FRAME_LEFT")?,
            Number((u.number(w)) - (u.number(u.get(u.class("SrpWeaponView")?, "FRAME_RIGHT")?))),
            w,
        ]);
        let ty = u.list(&[
            Number(0.0),
            u.get(u.class("SrpWeaponView")?, "FRAME_TOP")?,
            Number((u.number(h)) - (u.number(u.get(u.class("SrpWeaponView")?, "FRAME_BOTTOM")?))),
            h,
        ]);
        let mut i = Number(0.0);
        while u.compare(i, Number(3.0), Comparison::Less) {
            u.iteration()?;
            j = Number(0.0);
            while u.compare(j, Number(3.0), Comparison::Less) {
                u.iteration()?;
                sx = Number(
                    ((u.number(u.at(tx, u.plus(i, Number(1.0)))?)) - (u.number(u.at(tx, i)?)))
                        / ((u.number(u.at(xs, u.plus(i, Number(1.0)))?))
                            - (u.number(u.at(xs, i)?))),
                );
                sy = Number(
                    ((u.number(u.at(ty, u.plus(j, Number(1.0)))?)) - (u.number(u.at(ty, j)?)))
                        / ((u.number(u.at(u.at(ys, j)?, Number(1.0))?))
                            - (u.number(u.at(u.at(ys, j)?, Number(0.0))?))),
                );
                m = u.construct(
                    u.class("Matrix")?,
                    &[
                        sx,
                        Number(0.0),
                        Number(0.0),
                        sy,
                        Number(
                            (u.number(u.at(tx, i)?)) - ((u.number(u.at(xs, i)?)) * (u.number(sx))),
                        ),
                        Number(
                            (u.number(u.at(ty, j)?))
                                - ((u.number(u.at(u.at(ys, j)?, Number(0.0))?)) * (u.number(sy))),
                        ),
                    ],
                )?;
                u.send(g, "beginBitmapFill", &[art, m, Flag(false), Flag(true)])?;
                u.send(
                    g,
                    "drawRect",
                    &[
                        u.at(tx, i)?,
                        u.at(ty, j)?,
                        Number(
                            (u.number(u.at(tx, u.plus(i, Number(1.0)))?))
                                - (u.number(u.at(tx, i)?)),
                        ),
                        Number(
                            (u.number(u.at(ty, u.plus(j, Number(1.0)))?))
                                - (u.number(u.at(ty, j)?)),
                        ),
                    ],
                )?;
                u.send(g, "endFill", &[])?;
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(u.path(this, &["panel", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["panel", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["panel", "graphics"])?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.send(u.path(this, &["panel", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(u.number(Value::arg(args, 0)));
        let colour = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let bold = Flag(u.truth(Value::arg(args, 2)));

        let stock = if !u.path(this, &["content", "parent"])?.missing() {
            u.cast(
                u.path(this, &["content", "parent", "textFieldLabel"])?,
                u.class("TextField")?,
            )
        } else {
            Null
        };
        let format = if !stock.missing() {
            u.send(stock, "getTextFormat", &[])?
        } else {
            u.construct(u.class("TextFormat")?, &[])?
        };
        u.set(format, "size", size)?;
        u.set(format, "color", colour)?;
        u.set(format, "bold", bold)?;
        u.set(format, "align", u.get(u.class("TextFormatAlign")?, "LEFT")?)?;
        u.set(format, "leading", Number(0.0))?;
        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(field, "embedFonts", {
            let test = Flag(!stock.missing());
            if !u.truth(test) {
                test
            } else {
                u.get(stock, "embedFonts")?
            }
        })?;
        u.set(field, "defaultTextFormat", format)?;
        u.set(
            field,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "mouseEnabled", Flag(false))?;
        Ok(field)
    }

    fn state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.truth(u.path(this, &["box", "selected"])?) {
                u.text("1")
            } else {
                u.text("0")
            },
            Kind::String,
        ))
    }

    fn steps(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                (u.number(u.get(u.at(u.get(this, "sliders")?, key)?, "selectedIndex")?))
                    * (u.number(u.at(u.get(this, "units")?, key)?)),
            )],
        )?))))
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slider = Value::arg(args, 0);
        let value = Number(u.number(Value::arg(args, 1)));

        let on = Flag(u.truth(u.path(slider, &["slider", "enabled"])?));
        u.set(u.get(slider, "slider")?, "enabled", Flag(true))?;
        u.set(slider, "selectedIndex", value)?;
        u.send(u.get(slider, "slider")?, "validateNow", &[])?;
        u.set(u.get(slider, "slider")?, "enabled", on)?;
        if u.equals(
            slider,
            u.at(
                u.get(this, "sliders")?,
                u.get(u.class("SrpWeaponView")?, "DISTANCE")?,
            )?,
        ) {
            u.send(this, "centimetres", &[])?;
        }
        Ok(Undefined)
    }

    fn centimetres(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let slider = u.at(
            u.get(this, "sliders")?,
            u.get(u.class("SrpWeaponView")?, "DISTANCE")?,
        )?;
        if !u.get(slider, "textFieldValue")?.missing() {
            u.set(
                u.get(slider, "textFieldValue")?,
                "text",
                u.send(
                    this,
                    "withUnit",
                    &[u.send(
                        u.class("Math")?,
                        "round",
                        &[u.get(slider, "selectedIndex")?],
                    )?],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn with_unit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.send(
                u.send(u.get(this, "unit")?, "split", &[u.text("%1$s")])?,
                "join",
                &[u.plus(
                    if u.compare(value, Number(0.0), Comparison::Greater) {
                        u.text("+")
                    } else {
                        u.text("")
                    },
                    value,
                )],
            )?,
            Kind::String,
        ))
    }

    fn samples(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(
            if u.equals(key, u.get(u.class("SrpWeaponView")?, "DISTANCE")?) {
                u.list(&[
                    u.send(this, "withUnit", &[Number(-20.0)])?,
                    u.send(this, "withUnit", &[Number(50.0)])?,
                    u.send(this, "withUnit", &[Number(-10.0)])?,
                ])
            } else {
                u.at(u.get(u.class("SrpWeaponView")?, "SAMPLES")?, key)?
            },
        )
    }

    fn fit_values(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let mut field: Value;
        let mut shown: Value;
        let mut widest: Value;
        let mut sample: Value;
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                field = u.get(u.at(u.get(this, "sliders")?, key)?, "textFieldValue")?;
                if field.missing() {
                    continue;
                }
                shown = u.coerce(u.get(field, "text")?, Kind::String);
                u.set(field, "wordWrap", Flag(false))?;
                widest = Number(0.0);
                {
                    let iteration_values = u.send(this, "samples", &[key])?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        sample = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                        u.set(field, "text", sample)?;
                        widest = Number(u.number(u.send(
                            u.class("Math")?,
                            "max",
                            &[widest, u.get(field, "textWidth")?],
                        )?));
                    }
                }
                u.set(field, "text", shown)?;
                if u.compare(
                    u.get(field, "width")?,
                    u.plus(widest, u.get(u.class("SrpWeaponView")?, "VALUE_MARGIN")?),
                    Comparison::Less,
                ) {
                    u.set(
                        field,
                        "width",
                        u.plus(widest, u.get(u.class("SrpWeaponView")?, "VALUE_MARGIN")?),
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn grey(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let mut slider: Value;
        let on = Flag(!(u.truth(u.path(this, &["box", "selected"])?)));
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "ANGLES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                slider = u.at(u.get(this, "sliders")?, key)?;
                u.set(u.get(slider, "slider")?, "enabled", on)?;
                u.set(slider, "mouseChildren", on)?;
                u.set(
                    slider,
                    "alpha",
                    if u.truth(on) {
                        Number(1.0)
                    } else {
                        u.get(u.class("SrpWeaponView")?, "GREYED")?
                    },
                )?;
            }
        }
        Ok(Undefined)
    }

    fn get_ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let mut all = Flag(u.truth({
            let test = Flag(!u.equals(u.get(this, "savedWorld")?, u.text("")));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "title")?, u.text("")))
            }
        }));
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                all = Flag(u.truth({
                    let test = all;
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.at(u.get(this, "saved")?, key)?.missing())
                    }
                }));
            }
        }
        Ok(Flag(u.truth(all)))
    }

    fn shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "button")?, "visible", {
            let test = Flag(u.equals(
                u.path(this, &["content", "currentFrame"])?,
                u.get(u.class("SrpWeaponView")?, "FRAME")?,
            ));
            if !u.truth(test) {
                test
            } else {
                u.get(this, "ready")?
            }
        })?;
        u.set(u.get(this, "button")?, "alpha", Number(1.0))?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NAME", u.text("_srp_weapon_view_window"))?;
        u.set(this, "BUTTON", u.text("_srp_weapon_view"))?;
        u.set(this, "HIP", u.text("srp_weapon_fov"))?;
        u.set(this, "SIGHTS", u.text("srp_weapon_fov_aimed"))?;
        u.set(this, "SCOPES", u.text("srp_weapon_fov_scope"))?;
        u.set(this, "DISTANCE", u.text("srp_sight_distance"))?;
        u.set(this, "WORLD", u.text("srp_weapon_fov_world"))?;
        u.set(this, "TEXTS", u.text("srp_weapon_view_texts"))?;
        u.set(
            this,
            "SLIDERS",
            u.list(&[
                u.get(this, "HIP")?,
                u.get(this, "SIGHTS")?,
                u.get(this, "SCOPES")?,
                u.get(this, "DISTANCE")?,
            ]),
        )?;
        u.set(
            this,
            "ANGLES",
            u.list(&[
                u.get(this, "HIP")?,
                u.get(this, "SIGHTS")?,
                u.get(this, "SCOPES")?,
            ]),
        )?;
        u.set(this, "FRAME", Number(1.0))?;
        u.set(this, "GREYED", Number(0.45))?;
        u.set(
            this,
            "SNAP",
            u.record(&[
                ("srp_weapon_fov", Number(1.0)),
                ("srp_weapon_fov_aimed", Number(0.5)),
                ("srp_weapon_fov_scope", Number(0.25)),
                ("srp_sight_distance", Number(1.0)),
            ]),
        )?;
        u.set(
            this,
            "DEFAULTS",
            u.record(&[
                ("srp_weapon_fov", Number(65.0)),
                ("srp_weapon_fov_aimed", Number(32.5)),
                ("srp_weapon_fov_scope", Number(32.5)),
                ("srp_sight_distance", Number(0.0)),
            ]),
        )?;
        u.set(this, "VALUE_MARGIN", Number(10.0))?;
        u.set(
            this,
            "SAMPLES",
            u.record(&[
                ("srp_weapon_fov", u.list(&[u.text("100"), u.text("40")])),
                (
                    "srp_weapon_fov_aimed",
                    u.list(&[u.text("32.5"), u.text("65"), u.text("22.5")]),
                ),
                (
                    "srp_weapon_fov_scope",
                    u.list(&[u.text("16.25"), u.text("32.5"), u.text("22.75")]),
                ),
            ]),
        )?;
        u.set(this, "BUTTON_WIDTH", Number(127.0))?;
        u.set(this, "FRAME_LEFT", Number(6.0))?;
        u.set(this, "FRAME_RIGHT", Number(6.0))?;
        u.set(this, "FRAME_TOP", Number(39.0))?;
        u.set(this, "FRAME_BOTTOM", Number(6.0))?;
        u.set(this, "ART_INSIDE_END", Number(543.0))?;
        u.set(this, "TITLE_Y", Number(6.75))?;
        u.set(this, "CLOSE_RIGHT", Number(34.5))?;
        u.set(this, "CLOSE_SCALE", Number(0.756))?;
        u.set(this, "SIDE", Number(22.0))?;
        u.set(this, "SPACE", Number(12.0))?;
        u.set(this, "INSIDE", Number(300.0))?;
        u.set(this, "MARGIN", Number(12.0))?;
        u.set(this, "COLUMN_GAP", Number(24.0))?;
        u.set(this, "ROW_GAP", Number(12.0))?;
        u.set(this, "TAB_HEIGHT", Number(40.0))?;
        u.set(this, "BUTTON_GAP", Number(8.0))?;
        u.set(this, "BOX_ROW", Number(35.0))?;
        Ok(Undefined)
    }

    fn build_2_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(u.get(outer, "$this")?, "pick", &[Number(-1.0)])?;
        Ok(Undefined)
    }

    fn build_2_callback_2(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(u.get(outer, "$this")?, "pick", &[Number(3.0)])?;
        Ok(Undefined)
    }

    fn build_2_callback_3(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(u.get(outer, "$this")?, "pick", &[Number(-1.0)])?;
        Ok(Undefined)
    }

    fn build_2_callback_4(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(u.get(outer, "$this")?, "pick", &[Number(0.0)])?;
        Ok(Undefined)
    }

    fn build_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        let content = Value::arg(args, 0);
        let mut key: Value;
        let mut slider: Value;

        let mut tab: Value;
        u.set(this, "sliders", u.record(&[]))?;
        u.set(this, "tabs", u.list(&[]))?;
        u.set(this, "defaultText", u.text("Default settings"))?;
        u.set(this, "closeText", u.text("Close"))?;
        u.set(this, "title", u.text(""))?;
        u.set(this, "unit", u.text("%1$s cm"))?;
        u.set(this, "saved", u.record(&[]))?;
        u.set(this, "units", u.record(&[]))?;
        u.set(this, "savedWorld", u.text(""))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "content", content)?;
        u.set(this, "name", u.get(u.class("SrpWeaponView")?, "NAME")?)?;
        u.set(this, "visible", Flag(false))?;
        u.set(this, "button", u.construct(u.class("SetingsButton")?, &[])?)?;
        u.set(
            u.get(this, "button")?,
            "name",
            u.get(u.class("SrpWeaponView")?, "BUTTON")?,
        )?;
        u.set(u.get(this, "button")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "button")?, "focusable", Flag(true))?;
        u.set(u.get(this, "button")?, "toggle", Flag(false))?;
        u.set(u.get(this, "button")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "button")?,
            "width",
            u.get(u.class("SrpWeaponView")?, "BUTTON_WIDTH")?,
        )?;
        u.send(
            u.get(this, "button")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onOpen")?],
        )?;
        u.send(content, "addChild", &[u.get(this, "button")?])?;
        u.set(this, "backdrop", u.construct(u.class("Sprite")?, &[])?)?;
        u.send(
            u.get(this, "backdrop")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onBackdrop")?,
            ],
        )?;
        u.send(this, "addChild", &[u.get(this, "backdrop")?])?;
        u.set(this, "panel", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            u.get(this, "panel")?,
            "name",
            u.plus(u.get(u.class("SrpWeaponView")?, "NAME")?, u.text("_panel")),
        )?;
        u.send(this, "addChild", &[u.get(this, "panel")?])?;
        u.set(this, "frame", u.construct(u.class("Shape")?, &[])?)?;
        u.send(u.get(this, "panel")?, "addChild", &[u.get(this, "frame")?])?;
        u.set(
            this,
            "titleField",
            u.send(
                this,
                "text",
                &[Number(17.0), Number(13029585.0), Flag(true)],
            )?,
        )?;
        u.set(
            u.get(this, "titleField")?,
            "name",
            u.plus(u.get(u.class("SrpWeaponView")?, "NAME")?, u.text("_title")),
        )?;
        u.send(
            u.get(this, "panel")?,
            "addChild",
            &[u.get(this, "titleField")?],
        )?;
        u.set(
            this,
            "closeButton",
            u.construct(u.class("ButtonCloseWindow2")?, &[])?,
        )?;
        u.set(
            u.get(this, "closeButton")?,
            "name",
            u.plus(u.get(u.class("SrpWeaponView")?, "NAME")?, u.text("_close")),
        )?;
        u.set(u.get(this, "closeButton")?, "alpha", Number(1.0))?;
        u.set(
            u.get(this, "closeButton")?,
            "scaleX",
            u.set(
                u.get(this, "closeButton")?,
                "scaleY",
                u.get(u.class("SrpWeaponView")?, "CLOSE_SCALE")?,
            )?,
        )?;
        u.send(
            u.get(this, "closeButton")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onClose")?],
        )?;
        u.send(
            u.get(this, "panel")?,
            "addChild",
            &[u.get(this, "closeButton")?],
        )?;
        {
            let iteration_values = u.get(u.class("SrpWeaponView")?, "SLIDERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                slider = u.construct(u.class("SrvOptionSlider")?, &[])?;
                u.set(slider, "name", u.plus(u.text("_"), key))?;
                u.set(
                    slider,
                    "defaultValue",
                    u.at(u.get(u.class("SrpWeaponView")?, "DEFAULTS")?, key)?,
                )?;
                u.set(slider, "alpha", Number(1.0))?;
                u.send(u.get(this, "panel")?, "addChild", &[slider])?;
                u.put(u.get(this, "sliders")?, key, slider)?;
            }
        }
        u.send(
            u.at(
                u.get(this, "sliders")?,
                u.get(u.class("SrpWeaponView")?, "DISTANCE")?,
            )?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "centimetres")?],
        )?;
        u.set(this, "box", u.construct(u.class("CheckBoxSkinned")?, &[])?)?;
        u.set(
            u.get(this, "box")?,
            "name",
            u.plus(u.text("_"), u.get(u.class("SrpWeaponView")?, "WORLD")?),
        )?;
        u.set(u.get(this, "box")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "box")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "box")?, "focusable", Flag(true))?;
        u.set(u.get(this, "box")?, "selected", Flag(false))?;
        u.set(u.get(this, "box")?, "alpha", Number(1.0))?;
        u.send(
            u.get(this, "box")?,
            "addEventListener",
            &[u.get(u.class("Event")?, "SELECT")?, u.get(this, "grey")?],
        )?;
        u.send(u.get(this, "panel")?, "addChild", &[u.get(this, "box")?])?;
        u.set(this, "note", u.construct(u.class("TextField")?, &[])?)?;
        u.set(
            u.get(this, "note")?,
            "name",
            u.plus(u.get(u.class("SrpWeaponView")?, "NAME")?, u.text("_note")),
        )?;
        u.set(
            u.get(this, "note")?,
            "selectable",
            u.set(u.get(this, "note")?, "mouseEnabled", Flag(false))?,
        )?;
        u.set(u.get(this, "note")?, "wordWrap", Flag(true))?;
        u.set(u.get(this, "note")?, "multiline", Flag(true))?;
        u.set(
            u.get(this, "note")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.send(u.get(this, "panel")?, "addChild", &[u.get(this, "note")?])?;
        u.set(
            this,
            "resetButton",
            u.construct(u.class("SetingsButton")?, &[])?,
        )?;
        u.set(
            u.get(this, "resetButton")?,
            "name",
            u.plus(
                u.get(u.class("SrpWeaponView")?, "NAME")?,
                u.text("_default"),
            ),
        )?;
        u.set(u.get(this, "resetButton")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "resetButton")?, "focusable", Flag(true))?;
        u.set(u.get(this, "resetButton")?, "toggle", Flag(false))?;
        u.send(
            u.get(this, "resetButton")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onDefault")?],
        )?;
        u.send(
            u.get(this, "panel")?,
            "addChild",
            &[u.get(this, "resetButton")?],
        )?;
        u.set(
            this,
            "preview",
            u.construct(u.class("SrpWeaponPreview")?, &[])?,
        )?;
        u.send(
            u.get(this, "panel")?,
            "addChild",
            &[u.get(this, "preview")?],
        )?;
        let mut view = Number(0.0);
        while u.compare(view, Number(4.0), Comparison::Less) {
            u.iteration()?;
            tab = u.construct(u.class("InventoryTabButton")?, &[])?;
            u.set(
                tab,
                "name",
                u.add(&[
                    u.get(u.class("SrpWeaponView")?, "NAME")?,
                    u.text("_tab"),
                    view,
                ]),
            )?;
            u.set(tab, "autoSize", u.text("none"))?;
            u.set(tab, "toggle", Flag(true))?;
            u.set(tab, "focusable", Flag(true))?;
            u.send(
                tab,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "onTab")?],
            )?;
            u.send(u.get(this, "panel")?, "addChild", &[tab])?;
            u.send(u.get(this, "tabs")?, "push", &[tab])?;
            view = Number(f64::from(u.int(Number((u.number(view)) + 1.0))));
        }
        u.send(
            u.at(
                u.get(this, "sliders")?,
                u.get(u.class("SrpWeaponView")?, "SIGHTS")?,
            )?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.bind(scope, build_2_callback)],
        )?;
        u.send(
            u.at(
                u.get(this, "sliders")?,
                u.get(u.class("SrpWeaponView")?, "SCOPES")?,
            )?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.bind(scope, build_2_callback_2)],
        )?;
        u.send(
            u.at(
                u.get(this, "sliders")?,
                u.get(u.class("SrpWeaponView")?, "DISTANCE")?,
            )?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.bind(scope, build_2_callback_3)],
        )?;
        u.send(
            u.at(
                u.get(this, "sliders")?,
                u.get(u.class("SrpWeaponView")?, "HIP")?,
            )?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.bind(scope, build_2_callback_4)],
        )?;
        u.send(
            u.get(this, "box")?,
            "addEventListener",
            &[u.get(u.class("Event")?, "SELECT")?, u.get(this, "refresh")?],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_action_menu {
    use super::*;
    pub const SRV_ACTION_MENU: Panel = Panel {
        name: "SrvActionMenu",
        base: "survarium.menu.ActionMenu",
        interfaces: &[],
        shared: &[],
        instance: &[Method(
            "__setProp_menu_buttons_SrvActionMenu_Layer1_0",
            __set_prop_menu_buttons_srv_action_menu_layer1_0,
        )],
        start: None,
        create: Some(build),
    };

    fn __set_prop_menu_buttons_srv_action_menu_layer1_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "menu_buttons")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "menu_buttons")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "menu_buttons")?, "buttonWidth", Number(170.0))?;
        u.set(
            u.get(this, "menu_buttons")?,
            "direction",
            u.text("vertical"),
        )?;
        u.set(u.get(this, "menu_buttons")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "menu_buttons")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "menu_buttons")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "menu_buttons")?,
            "itemRendererName",
            u.text("SrvButtonV5Ch"),
        )?;
        u.set(u.get(this, "menu_buttons")?, "spacing", Number(0.0))?;
        u.set(u.get(this, "menu_buttons")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "menu_buttons")?,
                u.text("componentInspectorSetting"),
                Flag(false),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.menu.ActionMenu", &[])?;
        u.send(this, "__setProp_menu_buttons_SrvActionMenu_Layer1_0", &[])?;
        Ok(Undefined)
    }
}

pub mod srv_bind_key_list_render {
    use super::*;
    pub const SRV_BIND_KEY_LIST_RENDER: Panel = Panel {
        name: "SrvBindKeyListRender",
        base: "survarium.menu.BindKeyRender",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
            Method("frame41", frame41),
            Method("frame50", frame50),
            Method("frame60", frame60),
            Method("frame70", frame70),
            Method("frame80", frame80),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame41(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame50(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame60(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame70(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.menu.BindKeyRender", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
                Number(40.0),
                u.get(this, "frame41")?,
                Number(49.0),
                u.get(this, "frame50")?,
                Number(59.0),
                u.get(this, "frame60")?,
                Number(69.0),
                u.get(this, "frame70")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_button_promo {
    use super::*;
    pub const SRV_BUTTON_PROMO: Panel = Panel {
        name: "SrvButtonPromo",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
            Method("frame40", frame40),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame40(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
                Number(39.0),
                u.get(this, "frame40")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_inventory_listcopy {
    use super::*;
    pub const SRV_INVENTORY_LISTCOPY: Panel = Panel {
        name: "SrvInventoryListcopy",
        base: "scaleform.clik.controls.TileListSmoothR",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame10", frame10),
            Method("frame20", frame20),
            Method("frame30", frame30),
        ],
        start: None,
        create: Some(build),
    };

    fn frame10(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame20(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame30(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.TileListSmoothR", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(9.0),
                u.get(this, "frame10")?,
                Number(19.0),
                u.get(this, "frame20")?,
                Number(29.0),
                u.get(this, "frame30")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod srv_message_enter_promo {
    use super::*;
    pub const SRV_MESSAGE_ENTER_PROMO: Panel = Panel {
        name: "SrvMessageEnterPromo",
        base: "survarium.messages.MessageEnterPromo",
        interfaces: &[],
        shared: &[],
        instance: &[Method(
            "__setProp_textInput_SrvMessageEnterPromo_",
            __set_prop_text_input_srv_message_enter_promo_,
        )],
        start: None,
        create: Some(build),
    };

    fn __set_prop_text_input_srv_message_enter_promo_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "textInput")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "textInput")?, "actAsButton", Flag(true))?;
        u.set(u.get(this, "textInput")?, "defaultText", u.text(""))?;
        u.set(u.get(this, "textInput")?, "displayAsPassword", Flag(false))?;
        u.set(u.get(this, "textInput")?, "editable", Flag(true))?;
        u.set(u.get(this, "textInput")?, "enabled", Flag(true))?;
        u.set(u.get(this, "textInput")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "textInput")?, "focusable", Flag(true))?;
        u.set(u.get(this, "textInput")?, "maxChars", Number(30.0))?;
        u.set(u.get(this, "textInput")?, "text", u.text(""))?;
        u.set(u.get(this, "textInput")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "textInput")?,
                u.text("componentInspectorSetting"),
                Flag(false),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.messages.MessageEnterPromo", &[])?;
        u.send(this, "__setProp_textInput_SrvMessageEnterPromo_", &[])?;
        Ok(Undefined)
    }
}

pub mod srv_settings_wndow {
    use super::*;
    pub const SRV_SETTINGS_WNDOW: Panel = Panel {
        name: "SrvSettingsWndow",
        base: "survarium.menu.Settings",
        interfaces: &[],
        shared: &[],
        instance: &[Method(
            "__setProp_tabs_SrvSettingsWndow_Layer2_0",
            __set_prop_tabs_srv_settings_wndow_layer2_0,
        )],
        start: None,
        create: Some(build),
    };

    fn __set_prop_tabs_srv_settings_wndow_layer2_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tabs")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "tabs")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "tabs")?, "buttonWidth", Number(159.0))?;
        u.set(u.get(this, "tabs")?, "direction", u.text("horizontal"))?;
        u.set(u.get(this, "tabs")?, "enabled", Flag(true))?;
        u.set(u.get(this, "tabs")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "tabs")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "tabs")?,
            "itemRendererName",
            u.text("InventoryTabButton"),
        )?;
        u.set(u.get(this, "tabs")?, "spacing", Number(0.0))?;
        u.set(u.get(this, "tabs")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tabs")?,
                u.text("componentInspectorSetting"),
                Flag(false),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.menu.Settings", &[])?;
        u.send(this, "__setProp_tabs_SrvSettingsWndow_Layer2_0", &[])?;
        Ok(Undefined)
    }
}

pub const SRV_TILED_SPRITE: Panel = Panel {
    name: "SrvTiledSprite",
    base: "survarium.controls.TiledSprite",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod sv_button1_focused {
    use super::*;
    pub const SV_BUTTON1_FOCUSED: Panel = Panel {
        name: "SvButton1Focused",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame4", frame4),
            Method("frame8", frame8),
            Method("frame12", frame12),
            Method("frame22", frame22),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame4(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame8(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame12(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame22(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(3.0),
                u.get(this, "frame4")?,
                Number(7.0),
                u.get(this, "frame8")?,
                Number(11.0),
                u.get(this, "frame12")?,
                Number(21.0),
                u.get(this, "frame22")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button2 {
    use super::*;
    pub const SV_BUTTON2: Panel = Panel {
        name: "SvButton2",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame4", frame4),
            Method("frame8", frame8),
            Method("frame12", frame12),
            Method("frame22", frame22),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame4(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame8(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame12(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame22(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(3.0),
                u.get(this, "frame4")?,
                Number(7.0),
                u.get(this, "frame8")?,
                Number(11.0),
                u.get(this, "frame12")?,
                Number(21.0),
                u.get(this, "frame22")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub const TILED_SPRITE: Panel = Panel {
    name: "TiledSprite",
    base: "survarium.controls.TiledSprite",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};
