use super::*;

pub const BACK_BLACK: Panel = Panel {
    name: "BackBlack",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const BACK_TX: Panel = Panel {
    name: "backTx",
    base: "scaleform.clik.core.UIComponent",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const BACK_WHITE: Panel = Panel {
    name: "BackWhite",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod big_label {
    use super::*;
    pub const BIG_LABEL: Panel = Panel {
        name: "BigLabel",
        base: "scaleform.clik.controls.Label",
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
        u.base_init(this, "scaleform.clik.controls.Label", &[])?;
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

pub mod btn_rename_profile {
    use super::*;
    pub const BTN_RENAME_PROFILE: Panel = Panel {
        name: "BtnRenameProfile",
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

pub const BUTTON_BAR_CONTEXT: Panel = Panel {
    name: "ButtonBarContext",
    base: "scaleform.clik.controls.ButtonBar",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod button_close_window2 {
    use super::*;
    pub const BUTTON_CLOSE_WINDOW2: Panel = Panel {
        name: "ButtonCloseWindow2",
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

pub const CALIBRI_BOLD: Panel = Panel {
    name: "CalibriBold",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod check_box_skinned {
    use super::*;
    pub const CHECK_BOX_SKINNED: Panel = Panel {
        name: "CheckBoxSkinned",
        base: "survarium.buttons.CheckBoxMultiline",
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
        u.base_init(this, "survarium.buttons.CheckBoxMultiline", &[])?;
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

pub mod context_pattern {
    use super::*;
    pub const CONTEXT_PATTERN: Panel = Panel {
        name: "ContextPattern",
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

pub const DEFAULT_BUTTON_BAR: Panel = Panel {
    name: "DefaultButtonBar",
    base: "scaleform.clik.controls.ButtonBar",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod default_list_item_renderer {
    use super::*;
    pub const DEFAULT_LIST_ITEM_RENDERER: Panel = Panel {
        name: "DefaultListItemRenderer",
        base: "scaleform.clik.controls.ListItemRenderer",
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
        u.base_init(this, "scaleform.clik.controls.ListItemRenderer", &[])?;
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

pub mod enter_name_warning {
    use super::*;
    pub const ENTER_NAME_WARNING: Panel = Panel {
        name: "enter_name_warning",
        base: "survarium.buttons.ButtonWarning",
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
        u.base_init(this, "survarium.buttons.ButtonWarning", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub const FIXED_TEXT_PLAYER_NAME_VS: Panel = Panel {
    name: "FixedTextPlayerNameVS",
    base: "survarium.controls.FixedTextDots",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONT_AB: Panel = Panel {
    name: "Font_AB",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const FONTS_CB_BOLD: Panel = Panel {
    name: "Fonts_CB_Bold",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const HUD_PROFILE_SELECTOR: Panel = Panel {
    name: "HUDProfileSelector",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[
        Field("textField", Kind::Reference),
        Field("profileSelector", Kind::Reference),
    ],
    start: None,
    create: None,
};

pub mod loading_indicator {
    use super::*;
    pub const LOADING_INDICATOR: Panel = Panel {
        name: "LoadingIndicator",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame33", frame33)],
        start: None,
        create: Some(build),
    };

    fn frame33(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(32.0), u.get(this, "frame33")?],
        )?;
        Ok(Undefined)
    }
}

pub const MESSAGE_SMALL_BACKGROUND: Panel = Panel {
    name: "MessageSmallBackground",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const OPTION_SCROLLING_LIST: Panel = Panel {
    name: "OptionScrollingList",
    base: "scaleform.clik.controls.ScrollingList",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod option_stepper_arrow {
    use super::*;
    pub const OPTION_STEPPER_ARROW: Panel = Panel {
        name: "OptionStepper_Arrow",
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

pub mod option_stepper_srv_big {
    use super::*;
    pub const OPTION_STEPPER_SRV_BIG: Panel = Panel {
        name: "OptionStepperSrvBig",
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

pub mod options_list_renderer {
    use super::*;
    pub const OPTIONS_LIST_RENDERER: Panel = Panel {
        name: "OptionsListRenderer",
        base: "survarium.controls.ListItemRendererStyled",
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.ListItemRendererStyled", &[])?;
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
            ],
        )?;
        Ok(Undefined)
    }
}

pub const OSB_FNT: Panel = Panel {
    name: "OSB_fnt",
    base: "Font",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const PIXEL_BACKGROUND: Panel = Panel {
    name: "PixelBackground",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod pixel_font_bitmap_data {
    use super::*;
    pub const PIXEL_FONT_BITMAP_DATA: Panel = Panel {
        name: "pixelFontBitmapData",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(7.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(7.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub const PROP: Panel = Panel {
    name: "Prop",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[
        Field("next", Kind::Reference),
        Field("prev", Kind::Reference),
        Field("name", Kind::String),
        Field("start", Kind::Number),
        Field("delta", Kind::Number),
    ],
    start: None,
    create: None,
};

pub const RED_DEAD: Panel = Panel {
    name: "RedDead",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod research_swords {
    use super::*;
    pub const RESEARCH_SWORDS: Panel = Panel {
        name: "ResearchSwords",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(54.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(53.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod research_warning {
    use super::*;
    pub const RESEARCH_WARNING: Panel = Panel {
        name: "ResearchWarning",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(54.0))),
        ));
        let h = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(53.0))),
        ));
        u.base_init(this, "BitmapData", &[w, h])?;
        Ok(Undefined)
    }
}

pub mod s_scroll_bar_arrow {
    use super::*;
    pub const S_SCROLL_BAR_ARROW: Panel = Panel {
        name: "s_ScrollBar_arrow",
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

pub mod s_scroll_bar_thumb {
    use super::*;
    pub const S_SCROLL_BAR_THUMB: Panel = Panel {
        name: "s_ScrollBar_thumb",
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

pub mod s_scroll_bar_track {
    use super::*;
    pub const S_SCROLL_BAR_TRACK: Panel = Panel {
        name: "s_ScrollBar_track",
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

pub mod scroll_bar_arrow_empty {
    use super::*;
    pub const SCROLL_BAR_ARROW_EMPTY: Panel = Panel {
        name: "ScrollBar_arrow_empty",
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

pub const SELECTED_TAB_GLOW_PS: Panel = Panel {
    name: "SelectedTabGlowPs",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const SLIDER_SRV: Panel = Panel {
    name: "SliderSrv",
    base: "survarium.controls.SliderTrack",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod slider_track_ammo {
    use super::*;
    pub const SLIDER_TRACK_AMMO: Panel = Panel {
        name: "sliderTrack_ammo",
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

pub mod srv_button_skinned {
    use super::*;
    pub const SRV_BUTTON_SKINNED: Panel = Panel {
        name: "SrvButtonSkinned",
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

pub mod srv_button_v5_ch {
    use super::*;
    pub const SRV_BUTTON_V5_CH: Panel = Panel {
        name: "SrvButtonV5Ch",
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

pub mod srv_option_slider {
    use super::*;
    pub const SRV_OPTION_SLIDER: Panel = Panel {
        name: "SrvOptionSlider",
        base: "survarium.menu.OptionSlider",
        interfaces: &[],
        shared: &[],
        instance: &[Method(
            "__setProp_slider_option_slider_",
            __set_prop_slider_option_slider_,
        )],
        start: None,
        create: Some(build),
    };

    fn __set_prop_slider_option_slider_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "slider")?,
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

        u.set(u.get(this, "slider")?, "enabled", Flag(true))?;
        u.set(u.get(this, "slider")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "slider")?, "focusable", Flag(true))?;
        u.set(u.get(this, "slider")?, "liveDragging", Flag(true))?;
        u.set(u.get(this, "slider")?, "maximum", Number(4.0))?;
        u.set(u.get(this, "slider")?, "minimum", Number(1.0))?;
        u.set(u.get(this, "slider")?, "offsetLeft", Number(10.0))?;
        u.set(u.get(this, "slider")?, "offsetRight", Number(20.0))?;
        u.set(u.get(this, "slider")?, "snapInterval", Number(1.0))?;
        u.set(u.get(this, "slider")?, "snapping", Flag(true))?;
        u.set(u.get(this, "slider")?, "value", Number(0.0))?;
        u.set(u.get(this, "slider")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "slider")?,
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
        u.base_init(this, "survarium.menu.OptionSlider", &[])?;
        u.send(this, "__setProp_slider_option_slider_", &[])?;
        Ok(Undefined)
    }
}

pub mod srv_player_profile_tab {
    use super::*;
    pub const SRV_PLAYER_PROFILE_TAB: Panel = Panel {
        name: "SrvPlayerProfileTab",
        base: "survarium.buttons.ButtonStyledLabelProfile",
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
        u.base_init(this, "survarium.buttons.ButtonStyledLabelProfile", &[])?;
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

pub mod srv_player_profile_tab_hud {
    use super::*;
    pub const SRV_PLAYER_PROFILE_TAB_HUD: Panel = Panel {
        name: "SrvPlayerProfileTabHUD",
        base: "survarium.buttons.ButtonStyledLabelProfile",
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
        u.base_init(this, "survarium.buttons.ButtonStyledLabelProfile", &[])?;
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

pub mod srv_profile_selector {
    use super::*;
    pub const SRV_PROFILE_SELECTOR: Panel = Panel {
        name: "SrvProfileSelector",
        base: "survarium.player.ProfileSelector",
        interfaces: &[],
        shared: &[],
        instance: &[Method(
            "__setProp_tabPage_SrvProfileSelector_",
            __set_prop_tab_page_srv_profile_selector_,
        )],
        start: None,
        create: Some(build),
    };

    fn __set_prop_tab_page_srv_profile_selector_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tabPage")?,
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

        u.set(u.get(this, "tabPage")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "tabPage")?, "buttonWidth", Number(187.0))?;
        u.set(u.get(this, "tabPage")?, "direction", u.text("horizontal"))?;
        u.set(u.get(this, "tabPage")?, "enabled", Flag(true))?;
        u.set(u.get(this, "tabPage")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "tabPage")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "tabPage")?,
            "itemRendererName",
            u.text("SrvPlayerProfileTab"),
        )?;
        u.set(u.get(this, "tabPage")?, "spacing", Number(0.0))?;
        u.set(u.get(this, "tabPage")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tabPage")?,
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
        u.base_init(this, "survarium.player.ProfileSelector", &[])?;
        u.send(this, "__setProp_tabPage_SrvProfileSelector_", &[])?;
        Ok(Undefined)
    }
}

pub mod srv_profile_selector_hud {
    use super::*;
    pub const SRV_PROFILE_SELECTOR_HUD: Panel = Panel {
        name: "SrvProfileSelectorHUD",
        base: "survarium.player.ProfileSelector",
        interfaces: &[],
        shared: &[],
        instance: &[Method(
            "__setProp_tabPage_SrvProfileSelectorHUD_",
            __set_prop_tab_page_srv_profile_selector_hud_,
        )],
        start: None,
        create: Some(build),
    };

    fn __set_prop_tab_page_srv_profile_selector_hud_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tabPage")?,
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

        u.set(u.get(this, "tabPage")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "tabPage")?, "buttonWidth", Number(187.0))?;
        u.set(u.get(this, "tabPage")?, "direction", u.text("horizontal"))?;
        u.set(u.get(this, "tabPage")?, "enabled", Flag(true))?;
        u.set(u.get(this, "tabPage")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "tabPage")?, "focusable", Flag(true))?;
        u.set(
            u.get(this, "tabPage")?,
            "itemRendererName",
            u.text("SrvPlayerProfileTabHUD"),
        )?;
        u.set(u.get(this, "tabPage")?, "spacing", Number(0.0))?;
        u.set(u.get(this, "tabPage")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "tabPage")?,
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
        u.base_init(this, "survarium.player.ProfileSelector", &[])?;
        u.send(this, "__setProp_tabPage_SrvProfileSelectorHUD_", &[])?;
        Ok(Undefined)
    }
}

pub const SRV_PROFILE_TIP_RENDERER: Panel = Panel {
    name: "SrvProfileTipRenderer",
    base: "survarium.controls.ProfileTipRenderer",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub const SRV_SCROLL_BAR: Panel = Panel {
    name: "SrvScrollBar",
    base: "scaleform.clik.controls.ScrollBar",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srv_scroll_bar_arrow {
    use super::*;
    pub const SRV_SCROLL_BAR_ARROW: Panel = Panel {
        name: "SrvScrollBarArrow",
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

pub const SRV_SCROLL_BAR_SKINNED: Panel = Panel {
    name: "SrvScrollBarSkinned",
    base: "scaleform.clik.controls.ScrollBar",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srv_scroll_bar_thumb {
    use super::*;
    pub const SRV_SCROLL_BAR_THUMB: Panel = Panel {
        name: "SrvScrollBarThumb",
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

pub mod srv_scroll_bar_track {
    use super::*;
    pub const SRV_SCROLL_BAR_TRACK: Panel = Panel {
        name: "SrvScrollBarTrack",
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

pub mod srv_section_status_indicator {
    use super::*;
    pub const SRV_SECTION_STATUS_INDICATOR: Panel = Panel {
        name: "SrvSectionStatusIndicator",
        base: "survarium.controls.SectionStatusIndicator",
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
        u.base_init(this, "survarium.controls.SectionStatusIndicator", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub const SRV_SLIDER_LINE: Panel = Panel {
    name: "SrvSliderLine",
    base: "scaleform.clik.controls.Button",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srv_slider_thumb {
    use super::*;
    pub const SRV_SLIDER_THUMB: Panel = Panel {
        name: "SrvSliderThumb",
        base: "scaleform.clik.controls.Button",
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
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button1 {
    use super::*;
    pub const SV_BUTTON1: Panel = Panel {
        name: "SvButton1",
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

pub mod symbol_fonts {
    use super::*;
    pub const SYMBOL_FONTS: Panel = Panel {
        name: "SymbolFonts",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("tx1", Kind::Reference),
            Field("tx2", Kind::Reference),
            Field("textPoints", Kind::Reference),
            Field("textField2", Kind::Reference),
            Field("tx3", Kind::Reference),
            Field("tx4", Kind::Reference),
            Field("tx5", Kind::Reference),
            Field("tx6", Kind::Reference),
            Field("textField4", Kind::Reference),
            Field("textField", Kind::Reference),
            Field("textField5", Kind::Reference),
            Field("i", Kind::Uint),
            Field("tx", Kind::Reference),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "i", Number(0.0))?;

        while u.compare(
            u.get(this, "i")?,
            u.get(this, "numChildren")?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.set(
                this,
                "tx",
                u.cast(
                    u.send(this, "getChildAt", &[u.get(this, "i")?])?,
                    u.class("TextField")?,
                ),
            )?;
            if u.truth(u.get(this, "tx")?) {
                u.set(u.get(this, "tx")?, "text", u.text("Abcdefg124 Абцдфг 1231"))?;
            }
            u.set(this, "i", Number((u.number(u.get(this, "i")?)) + 1.0))?;
        }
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

pub mod text_input_friend_name {
    use super::*;
    pub const TEXT_INPUT_FRIEND_NAME: Panel = Panel {
        name: "TextInputFriendName",
        base: "survarium.controls.SrvTextInput",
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
        u.base_init(this, "survarium.controls.SrvTextInput", &[])?;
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

pub const WHITE_DEAD: Panel = Panel {
    name: "WhiteDead",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};
