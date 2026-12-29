use super::*;

pub mod message_apply {
    use super::*;
    pub const MESSAGE_APPLY: Panel = Panel {
        name: "survarium.messages.MessageApply",
        base: "survarium.messages.MessageAccept",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_patternSprite", Kind::Reference),
            Field("_patternOverSprite", Kind::Reference),
            Field("_pattern", Kind::Reference),
            Field("textOffset", Kind::Uint),
            Field("offset", Kind::Uint),
            Field("buttonsSpace", Kind::Uint),
            Field("textField", Kind::Reference),
            Field("background", Kind::Reference),
            Method("cleanUp", clean_up),
            Method("configUI", config_ui),
            Method("updateLayout", update_layout),
            Method("updatePattern", update_pattern),
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
            Method("onRemoved", on_removed),
        ],
        start: None,
        create: Some(build),
    };

    fn clean_up(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = args.first().copied().unwrap_or(Null);
        u.base_send(this, "survarium.messages.MessageAccept", "cleanUp", &[e])?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "onRemoved")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageAccept", "configUI", &[])?;
        if (u.truth(u.get(this, "_data")?)) && (u.truth(u.get(this, "textField")?)) {
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "text"])?,
            )?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                    u.get(this, "onRemoved")?,
                ],
            )?;
            if u.truth(u.get(this, "_data")?) {
                if u.truth(u.path(this, &["_data", "label_ok"])?) {
                    u.set(
                        u.get(this, "btnAccept")?,
                        "label",
                        u.path(this, &["_data", "label_ok"])?,
                    )?;
                    u.send(u.get(this, "btnAccept")?, "validateNow", &[])?;
                }
                if u.truth(u.path(this, &["_data", "label_cancel"])?) {
                    u.set(
                        u.get(this, "btnCancel")?,
                        "label",
                        u.path(this, &["_data", "label_cancel"])?,
                    )?;
                    u.send(u.get(this, "btnCancel")?, "validateNow", &[])?;
                }
            }
            if u.compare(
                u.path(this, &["btnAccept", "textField", "textWidth"])?,
                u.path(this, &["btnAccept", "textField", "width"])?,
                Comparison::Greater,
            ) {
                u.set(u.get(this, "btnAccept")?, "autoSize", u.text("left"))?;
                u.send(u.get(this, "btnAccept")?, "validateNow", &[])?;
                u.set(
                    u.get(this, "btnCancel")?,
                    "width",
                    u.path(this, &["btnAccept", "width"])?,
                )?;
            }
            u.send(this, "updateLayout", &[])?;
            u.send(this, "updatePattern", &[])?;
        }
        Ok(Undefined)
    }

    fn update_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "background")?,
            "width",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.plus(
                        u.path(this, &["textField", "width"])?,
                        Number((u.number(u.get(this, "textOffset")?)) * (2.0)),
                    ),
                    Number(150.0),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "background")?,
            "height",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.add(&[
                        u.path(this, &["textField", "textHeight"])?,
                        Number((u.number(u.get(this, "textOffset")?)) * (2.0)),
                        u.path(this, &["btnAccept", "height"])?,
                        u.get(this, "offset")?,
                    ]),
                    Number(80.0),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "x",
            Number(
                (((u.number(u.path(this, &["background", "width"])?)) / (2.0))
                    - (u.number(u.path(this, &["btnAccept", "width"])?)))
                    - ((u.number(u.get(this, "buttonsSpace")?)) / (2.0)),
            ),
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "y",
            Number(
                ((u.number(u.path(this, &["background", "height"])?))
                    - (u.number(u.path(this, &["btnAccept", "height"])?)))
                    - (u.number(u.get(this, "offset")?)),
            ),
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "x",
            u.plus(
                Number((u.number(u.path(this, &["background", "width"])?)) / (2.0)),
                Number((u.number(u.get(this, "buttonsSpace")?)) / (2.0)),
            ),
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "y",
            u.path(this, &["btnAccept", "y"])?,
        )?;
        Ok(Undefined)
    }

    fn update_pattern(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_body: Value;
        let mut gr: Value;
        let rect_w: Value;
        let rect_h: Value;
        let off_size: Value;
        let offset = Number(f64::from(u.int(Number(8.0)) as u32));
        if (u.truth(u.get(this, "_pattern")?)) && (u.truth(u.get(this, "_patternSprite")?)) {
            v_body = u.get(this, "background")?;
            if u.compare(
                u.path(this, &["btnAccept", "x"])?,
                Number(10.0),
                Comparison::Less,
            ) {
                off_size = Number(f64::from(u.int(Number(
                    -((u.number(u.path(this, &["btnAccept", "x"])?)) - (10.0)),
                ))));
                {
                    let target_obj = v_body;
                    u.set(
                        target_obj,
                        "width",
                        u.plus(
                            u.get(target_obj, "width")?,
                            Number((2.0) * (u.number(off_size))),
                        ),
                    )?
                };
                {
                    let target_obj = v_body;
                    u.set(
                        target_obj,
                        "x",
                        Number((u.number(u.get(target_obj, "x")?)) - (u.number(off_size))),
                    )?
                };
            }
            u.set(u.get(this, "_patternSprite")?, "alpha", Number(0.2))?;
            u.set(
                u.get(this, "_patternSprite")?,
                "x",
                Number((u.number(u.plus(u.get(v_body, "x")?, offset))) - (1.0)),
            )?;
            u.set(
                u.get(this, "_patternSprite")?,
                "y",
                u.plus(u.get(v_body, "y")?, offset),
            )?;
            u.set(
                u.get(this, "_patternOverSprite")?,
                "x",
                u.path(this, &["_patternSprite", "x"])?,
            )?;
            u.set(
                u.get(this, "_patternOverSprite")?,
                "y",
                u.path(this, &["_patternSprite", "y"])?,
            )?;
            gr = u.path(this, &["_patternSprite", "graphics"])?;
            u.send(gr, "clear", &[])?;
            rect_w = Number(f64::from(u.int(Number(
                (u.number(u.get(v_body, "width")?)) - ((u.number(offset)) * (2.0)),
            ))));
            rect_h = Number(f64::from(u.int(Number(
                (u.number(u.get(v_body, "height")?)) - ((u.number(offset)) * (2.0)),
            ))));
            u.send(
                gr,
                "beginBitmapFill",
                &[u.get(this, "_pattern")?, Null, Flag(true), Flag(true)],
            )?;
            u.send(gr, "drawRect", &[Number(0.0), Number(0.0), rect_w, rect_h])?;
            u.send(gr, "endFill", &[])?;
            gr = u.path(this, &["_patternOverSprite", "graphics"])?;
            u.send(gr, "clear", &[])?;
            u.send(gr, "beginFill", &[Number(0.0), Number(0.7)])?;
            u.send(gr, "drawRect", &[Number(0.0), Number(0.0), rect_w, rect_h])?;
            u.send(gr, "endFill", &[])?;
        }
        Ok(Undefined)
    }

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.messages.MessageAccept",
            "onMessageCancel",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            if u.is(u.path(this, &["_data", "onNo"])?, u.class("Function")?) {
                u.send(u.get(this, "_data")?, "onNo", &[])?;
            }
            u.set(u.get(this, "_data")?, "onNo", Null)?;
            u.set(u.get(this, "_data")?, "onYes", Null)?;
        }
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let fn_: Value;

        u.base_send(
            this,
            "survarium.messages.MessageAccept",
            "onMessageAccept",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            fn_ = u.cast(u.path(this, &["_data", "onYes"])?, u.class("Function")?);
            u.set(u.get(this, "_data")?, "onNo", Null)?;
            u.set(u.get(this, "_data")?, "onYes", Null)?;
            if u.is(fn_, u.class("Function")?) {
                u.call(fn_, &[u.get(this, "_data")?])?;
            }
        }
        Ok(Undefined)
    }

    fn on_removed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onMessageCancel", &[Null])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_patternSprite",
            u.construct(u.class("Sprite")?, &[])?,
        )?;
        u.set(
            this,
            "_patternOverSprite",
            u.construct(u.class("Sprite")?, &[])?,
        )?;
        u.set(
            this,
            "_pattern",
            u.construct(u.class("ContextPattern")?, &[])?,
        )?;
        u.set(this, "textOffset", Number(32.0))?;
        u.set(this, "offset", Number(10.0))?;
        u.set(this, "buttonsSpace", Number(4.0))?;
        u.set(this, "textField", u.construct(u.class("TextField")?, &[])?)?;
        u.set(
            this,
            "background",
            u.construct(u.class("MessageSmallBackground")?, &[])?,
        )?;
        u.base_init(this, "survarium.messages.MessageAccept", &[])?;
        u.send(this, "addChild", &[u.get(this, "background")?])?;
        u.set(u.get(this, "background")?, "width", Number(300.0))?;
        let fr_label = u.construct(
            u.class("TextFormat")?,
            &[
                u.text("Calibri"),
                Number(18.0),
                Number(12568775.0),
                Flag(true),
            ],
        )?;
        u.set(
            fr_label,
            "align",
            u.get(u.class("TextFormatAlign")?, "CENTER")?,
        )?;
        let filters = u.list(&[u.construct(
            u.class("DropShadowFilter")?,
            &[
                Number(2.0),
                Number(90.0),
                Number(0.0),
                Number(1.0),
                Number(3.0),
                Number(3.0),
            ],
        )?]);
        u.set(u.get(this, "textField")?, "x", u.get(this, "textOffset")?)?;
        u.set(u.get(this, "textField")?, "y", u.get(this, "textOffset")?)?;
        u.set(
            u.get(this, "textField")?,
            "width",
            Number(
                (u.number(u.path(this, &["background", "width"])?))
                    - ((u.number(u.get(this, "textOffset")?)) * (2.0)),
            ),
        )?;
        u.set(u.get(this, "textField")?, "selectable", Flag(false))?;
        u.set(
            fr_label,
            "align",
            u.get(u.class("TextFormatAlign")?, "CENTER")?,
        )?;
        u.set(u.get(this, "textField")?, "wordWrap", Flag(true))?;
        u.set(u.get(this, "textField")?, "multiline", Flag(true))?;
        u.set(
            u.get(this, "textField")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(u.get(this, "textField")?, "defaultTextFormat", fr_label)?;
        u.set(u.get(this, "textField")?, "filters", filters)?;
        u.send(this, "addChild", &[u.get(this, "textField")?])?;
        u.send(this, "addChild", &[u.get(this, "btnAccept")?])?;
        u.send(this, "addChild", &[u.get(this, "btnCancel")?])?;
        Ok(Undefined)
    }
}

pub mod message_eula {
    use super::*;
    pub const MESSAGE_EULA: Panel = Panel {
        name: "survarium.messages.MessageEULA",
        base: "survarium.messages.MessageAccept",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textField", Kind::Reference),
            Field("labelField", Kind::Reference),
            Field("background", Kind::Reference),
            Field("scrollBar", Kind::Reference),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
            Method("checkAcceptBtnState", check_accept_btn_state),
            Method("checkAcceptBtn", check_accept_btn),
            Method("onRemoved", on_removed),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageAccept", "configUI", &[])?;
        if (u.truth(u.get(this, "_data")?)) && (u.truth(u.get(this, "textField")?)) {
            u.send(
                u.get(this, "textField")?,
                "addEventListener",
                &[u.text("stateChange"), u.get(this, "checkAcceptBtnState")?],
            )?;
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "text"])?,
            )?;
            u.set(
                u.get(this, "labelField")?,
                "text",
                u.path(this, &["_data", "label_window"])?,
            )?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                    u.get(this, "onRemoved")?,
                    Flag(false),
                    Number(1.0),
                ],
            )?;
            u.send(
                u.get(this, "textField")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "SCROLL")?,
                    u.get(this, "checkAcceptBtn")?,
                ],
            )?;
            u.set(u.get(this, "textField")?, "position", Number(0.0))?;
            if u.truth(u.get(this, "_data")?) {
                if u.truth(u.path(this, &["_data", "label_ok"])?) {
                    u.set(
                        u.get(this, "btnAccept")?,
                        "label",
                        u.path(this, &["_data", "label_ok"])?,
                    )?;
                }
                if u.truth(u.path(this, &["_data", "label_cancel"])?) {
                    u.set(
                        u.get(this, "btnCancel")?,
                        "label",
                        u.path(this, &["_data", "label_cancel"])?,
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageAccept", "draw", &[])?;
        Ok(Undefined)
    }

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_data")?) {
            if u.is(u.path(this, &["_data", "onNo"])?, u.class("Function")?) {
                u.send(u.get(this, "_data")?, "onNo", &[])?;
            }
            u.set(u.get(this, "_data")?, "onNo", Null)?;
            u.set(u.get(this, "_data")?, "onYes", Null)?;
        }
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "onRemoved")?,
            ],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?, u.text("no")],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("cancel_changes"),
                u.path(this, &["_data", "selectedIndex"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.path(this, &["btnAccept", "enabled"])?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_data")?) {
            if u.is(u.path(this, &["_data", "onYes"])?, u.class("Function")?) {
                u.send(u.get(this, "_data")?, "onYes", &[])?;
            }
            u.set(u.get(this, "_data")?, "onNo", Null)?;
            u.set(u.get(this, "_data")?, "onYes", Null)?;
        }
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "onRemoved")?,
            ],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?, u.text("yes"), u.get(this, "_data")?],
        )?;
        Ok(Undefined)
    }

    fn check_accept_btn_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "textField")?,
            "removeEventListener",
            &[u.text("stateChange"), u.get(this, "checkAcceptBtnState")?],
        )?;
        u.send(this, "checkAcceptBtn", &[])?;
        Ok(Undefined)
    }

    fn check_accept_btn(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(
            u.path(this, &["textField", "position"])?,
            u.path(this, &["textField", "textField", "maxScrollV"])?,
        ) {
            u.send(
                u.get(this, "textField")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "SCROLL")?,
                    u.get(this, "checkAcceptBtn")?,
                ],
            )?;
            u.set(u.get(this, "btnAccept")?, "enabled", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn on_removed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onMessageCancel", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "textField",
            u.construct(u.class("EulaTextArea")?, &[])?,
        )?;
        u.set(this, "labelField", u.construct(u.class("BigLabel")?, &[])?)?;
        u.set(
            this,
            "background",
            u.construct(u.class("BackgroundEULA")?, &[])?,
        )?;
        u.set(
            this,
            "scrollBar",
            u.construct(u.class("SrvScrollBarSkinned")?, &[])?,
        )?;
        u.set(
            this,
            "btnAccept",
            u.construct(u.class("SvButton1Focused")?, &[])?,
        )?;
        u.set(
            this,
            "btnCancel",
            u.construct(u.class("SrvButtonSkinned")?, &[])?,
        )?;
        u.base_init(this, "survarium.messages.MessageAccept", &[])?;
        u.set(u.get(this, "textField")?, "name", u.text("CCA"))?;
        u.set(u.get(this, "textField")?, "text", u.text(""))?;
        u.set(
            u.get(this, "textField")?,
            "scrollBar",
            u.get(this, "scrollBar")?,
        )?;
        u.send(this, "addChild", &[u.get(this, "background")?])?;
        u.send(this, "addChild", &[u.get(this, "scrollBar")?])?;
        u.send(this, "addChild", &[u.get(this, "textField")?])?;
        u.send(this, "addChild", &[u.get(this, "labelField")?])?;
        u.set(
            u.get(this, "scrollBar")?,
            "x",
            Number((u.number(u.path(this, &["background", "width"])?)) - (20.0)),
        )?;
        u.set(
            u.get(this, "scrollBar")?,
            "height",
            Number((u.number(u.path(this, &["background", "height"])?)) - (140.0)),
        )?;
        u.set(u.get(this, "labelField")?, "x", Number(18.0))?;
        u.set(u.get(this, "labelField")?, "y", Number(5.0))?;
        u.set(u.get(this, "textField")?, "editable", Flag(false))?;
        _ = u.list(&[u.construct(
            u.class("DropShadowFilter")?,
            &[
                Number(2.0),
                Number(45.0),
                Number(0.0),
                Number(1.0),
                Number(3.0),
                Number(3.0),
            ],
        )?]);
        u.set(u.get(this, "textField")?, "x", Number(22.0))?;
        u.set(u.get(this, "textField")?, "y", Number(66.0))?;
        u.set(u.get(this, "scrollBar")?, "y", Number(70.0))?;
        u.send(
            u.get(this, "textField")?,
            "setSize",
            &[
                Number((u.number(u.path(this, &["background", "width"])?)) - (55.0)),
                Number((u.number(u.path(this, &["background", "height"])?)) - (135.0)),
            ],
        )?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "btnAccept")?,
            "y",
            Number(
                ((u.number(u.path(this, &["background", "height"])?))
                    - (u.number(u.path(this, &["btnAccept", "height"])?)))
                    - (12.0),
            ),
        )?;
        u.send(this, "addChild", &[u.get(this, "btnAccept")?])?;
        u.set(
            u.get(this, "btnCancel")?,
            "x",
            u.plus(
                Number((u.number(u.path(this, &["background", "width"])?)) / (2.0)),
                Number(3.0),
            ),
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "y",
            u.path(this, &["btnAccept", "y"])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "btnCancel")?])?;
        u.set(
            u.get(this, "btnAccept")?,
            "x",
            Number(
                ((u.number(u.path(this, &["btnCancel", "x"])?))
                    - (u.number(u.path(this, &["btnCancel", "width"])?)))
                    - (3.0),
            ),
        )?;
        Ok(Undefined)
    }
}
