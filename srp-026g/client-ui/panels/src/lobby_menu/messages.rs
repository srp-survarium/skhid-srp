use super::*;

pub mod message_accept_base {
    use super::*;
    pub const MESSAGE_ACCEPT_BASE: Panel = Panel {
        name: "survarium.messages.MessageAcceptBase",
        base: "survarium.messages.MessageInfoBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("handleInput", handle_input),
            Method("onMessageCancel", on_message_cancel),
            Method("cancelByEsc", cancel_by_esc),
        ],
        start: None,
        create: None,
    };

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if (u.truth(u.send(event, "isDefaultPrevented", &[])?))
            || (u.truth(u.get(event, "handled")?))
        {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                0
            } else if case_value == u.get(u.class("Keyboard")?, "BACKSPACE")? {
                1
            } else {
                2
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyUp")) {
                    u.send(this, "onMessageAccept", &[Null])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.equals(u.get(details, "value")?, u.text("keyUp"))
                    && u.is(
                        Flag(!(u.truth(u.path(this, &["stage", "focus"])?))),
                        u.class("TextField")?,
                    )
                {
                    u.send(this, "onMessageCancel", &[Null])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?],
        )?;
        Ok(Undefined)
    }

    fn cancel_by_esc(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onMessageCancel", &[Null])?;
        Ok(Undefined)
    }
}

pub mod message_announce {
    use super::*;
    pub const MESSAGE_ANNOUNCE: Panel = Panel {
        name: "survarium.messages.MessageAnnounce",
        base: "survarium.messages.MessageInfoBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textField", Kind::Reference),
            Field("btnAccept", Kind::Any),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageInfoBase", "configUI", &[])?;
        u.set(
            this,
            "constraints",
            u.construct(
                u.class("scaleform.clik.utils.Constraints")?,
                &[this, u.text("counterScale")],
            )?,
        )?;
        u.send(
            u.get(this, "constraints")?,
            "addElement",
            &[
                u.text("textField"),
                u.get(this, "textField")?,
                u.get(u.class("scaleform.clik.utils.Constraints")?, "ALL")?,
            ],
        )?;
        u.send(
            u.get(this, "constraints")?,
            "addElement",
            &[
                u.text("yesBtn"),
                u.get(this, "btnAccept")?,
                Number(f64::from(2_i32 | 8_i32)),
            ],
        )?;
        u.set(
            u.get(this, "textField")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(u.get(this, "textField")?, "wordWrap", Flag(false))?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "btnAccept")?, u.text("ok")],
        )?;
        u.set(this, "tabEnabled", Flag(true))?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) && u.truth(u.get(this, "_data")?)
        {
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "text"])?,
            )?;
        }
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.messages.MessageInfoBase",
            "onMessageAccept",
            &[],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("announce_ok_clicked")],
        )?;
        Ok(Undefined)
    }
}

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
            Field("_price", Kind::Reference),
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
            if (!u.path(this, &["_data", "silver"])?.missing())
                && (u.get(this, "_price")?.missing())
            {
                u.set(
                    this,
                    "_price",
                    u.construct(u.class("SrvCostLabelShared")?, &[])?,
                )?;
                u.set(u.get(this, "_price")?, "moveIcon", Flag(true))?;
                u.set(
                    u.path(this, &["_price", "textField"])?,
                    "autoSize",
                    u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
                )?;
                u.set(
                    u.get(this, "_price")?,
                    "cost",
                    Number(f64::from(u.int(u.path(this, &["_data", "silver"])?) as u32)),
                )?;
                u.send(this, "addChild", &[u.get(this, "_price")?])?;
            }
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
        let left: Value;
        let right: Value;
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
        let mut price_row = Number(0.0);
        if !u.get(this, "_price")?.missing() {
            left = Number(u.number(u.path(this, &["_price", "icon", "x"])?));
            right = Number(u.number(u.plus(
                u.path(this, &["_price", "textField", "x"])?,
                u.path(this, &["_price", "textField", "width"])?,
            )));
            u.set(
                u.get(this, "_price")?,
                "x",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        ((u.number(u.path(this, &["background", "width"])?)) / (2.0))
                            - ((u.number(u.plus(left, right))) / (2.0)),
                    )],
                )?,
            )?;
            u.set(
                u.get(this, "_price")?,
                "y",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (u.number(u.add(&[
                            u.path(this, &["textField", "y"])?,
                            u.path(this, &["textField", "textHeight"])?,
                            Number(14.0),
                        ]))) - (u.number(u.path(this, &["_price", "textField", "y"])?)),
                    )],
                )?,
            )?;
            price_row = Number(u.number(u.plus(
                Number(14.0),
                u.path(this, &["_price", "textField", "height"])?,
            )));
        }
        u.set(
            u.get(this, "background")?,
            "height",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.add(&[
                        u.path(this, &["textField", "textHeight"])?,
                        price_row,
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
        u.set(this, "buttonsSpace", Number(1.0))?;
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

pub mod message_apply_external {
    use super::*;
    pub const MESSAGE_APPLY_EXTERNAL: Panel = Panel {
        name: "survarium.messages.MessageApplyExternal",
        base: "survarium.messages.MessageApply",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("configUI", config_ui),
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_data", u.record(&[("text", u.get(this, "_data")?)]))?;
        u.base_send(this, "survarium.messages.MessageApply", "configUI", &[])?;
        Ok(Undefined)
    }

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.messages.MessageApply",
            "onMessageCancel",
            &[],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("system_message_clicked"),
                u.get(this, "_id")?,
                Flag(false),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.messages.MessageApply",
            "onMessageAccept",
            &[],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("system_message_clicked"),
                u.get(this, "_id")?,
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod message_ask {
    use super::*;
    pub const MESSAGE_ASK: Panel = Panel {
        name: "survarium.messages.MessageAsk",
        base: "survarium.messages.MessageAccept",
        interfaces: &[],
        shared: &[
            Field("MAX_STEPS", Kind::Int),
            Field("CONSUMABLE_START_COUNT", Kind::Int),
        ],
        instance: &[
            Field("_step", Kind::Uint),
            Field("_price", Kind::Number),
            Field("slider", Kind::Reference),
            Field("_windowLabel", Kind::Reference),
            Field("_ItemLabel", Kind::Reference),
            Field("_CountLabel", Kind::Reference),
            Field("_costLabel", Kind::Reference),
            Field("_CountPrice", Kind::Reference),
            Field("_priceLabel", Kind::Reference),
            Field("content", Kind::Reference),
            Field("_CountLabel2", Kind::Reference),
            Field("background", Kind::Reference),
            Method("hideSlider", hide_slider),
            Method("setSliderProp", set_slider_prop),
            Method("onSliderUpdate", on_slider_update),
            Method("updateSlider", update_slider),
            Method("configUI", config_ui),
            Method("updateCostPos", update_cost_pos),
            Method("update_slider", update_slider_2),
            Method("startCount", start_count),
            Method("cleanUp", clean_up),
            Method("onMessageAccept", on_message_accept),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn hide_slider(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "slider")?, "visible", Flag(false))?;
        u.set(u.get(this, "_CountLabel")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn set_slider_prop(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v_max = Number(u.number(args.first().copied().unwrap_or(Number(100.0))));
        let v_step = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(1.0))) as u32,
        ));
        let mut v_default = Number(f64::from(
            u.int(args.get(2).copied().unwrap_or(Number(0.0))) as u32,
        ));
        if (!(u.truth(v_default))) || (u.compare(v_default, v_max, Comparison::Greater)) {
            v_default = Number(f64::from(u.int(v_step) as u32));
        }
        u.set(u.get(this, "slider")?, "maximum", v_max)?;
        u.set(
            u.get(this, "slider")?,
            "minimum",
            if u.compare(v_step, v_max, Comparison::Greater) {
                v_max
            } else {
                v_step
            },
        )?;
        u.set(u.get(this, "slider")?, "stepSize", v_step)?;
        u.set(u.get(this, "slider")?, "value", v_default)?;
        u.send(this, "onSliderUpdate", &[])?;
        Ok(Undefined)
    }

    fn on_slider_update(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let sliderpos = Number(f64::from(u.int(u.path(this, &["slider", "value"])?)));
        let ammount = Number(f64::from(u.int(Number(
            ((u.number(sliderpos)) / (u.number(u.get(this, "_step")?)))
                * (u.number(u.get(this, "_price")?)),
        ))));
        u.set(u.get(this, "_CountPrice")?, "cost", ammount)?;
        if u.compare(u.get(this, "_step")?, Number(1.0), Comparison::Greater) {
            u.set(
                u.get(this, "_CountLabel")?,
                "text",
                u.plus(u.text("x"), u.send(u.get(this, "_step")?, "toString", &[])?),
            )?;
        } else {
            u.set(
                u.get(this, "_CountLabel")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("item_piece_postfix")],
                )?,
            )?;
        }
        u.set(u.get(this, "_CountLabel")?, "visible", Flag(false))?;
        if u.equals(sliderpos, Number(0.0)) {
            u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        } else {
            u.set(u.get(this, "btnAccept")?, "enabled", Flag(true))?;
        }
        if u.truth(u.path(this, &["slider", "visible"])?) {
            u.send(this, "updateCostPos", &[])?;
            u.set(u.get(this, "_costLabel")?, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn update_slider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let mut to_set = Number(0.0);
        if u.equals(u.path(event, &["target", "name"])?, u.text("btnMax")) {
            to_set = Number(f64::from(
                u.int(u.path(this, &["slider", "maximum"])?) as u32
            ));
        }
        u.set(u.get(this, "slider")?, "value", to_set)?;
        u.send(u.get(this, "slider")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let icon: Value;

        let total_w: Value;
        u.base_send(this, "survarium.messages.MessageAccept", "configUI", &[])?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "btnAccept")?, u.text("accept")],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[u.get(this, "_windowLabel")?, u.text("buy")],
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("buy")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(
            u.get(this, "_costLabel")?,
            "text",
            u.plus(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("cost")],
                )?,
                u.text(":"),
            ),
        )?;
        u.send(
            u.get(this, "slider")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "onSliderUpdate")?],
        )?;
        u.send(
            u.get(this, "btnClose")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageCancel")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(u.get(this, "_CountLabel")?, "visible", Flag(false))?;
        if u.truth(u.get(this, "_data")?) {
            u.send(
                u.path(this, &["slider", "icon"])?,
                "gotoAndStop",
                &[Number(1.0)],
            )?;

            u.set(this, "_price", u.path(this, &["_data", "price"])?)?;

            if (u.compare(
                u.path(this, &["_data", "count"])?,
                Number(1.0),
                Comparison::Greater,
            )) || (u.truth(u.path(this, &["_data", "is_stack"])?))
            {
                u.send(this, "update_slider", &[])?;
                u.send(u.get(this, "background")?, "gotoAndStop", &[Number(1.0)])?;
            } else {
                u.send(this, "hideSlider", &[])?;
                u.set(u.get(this, "_priceLabel")?, "visible", Flag(false))?;
            }
            u.set(
                u.get(this, "_ItemLabel")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
            if u.truth(u.path(this, &["_data", "icon"])?) {
                icon = u.path(this, &["_data", "icon"])?;
                u.set(
                    icon,
                    "x",
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(0.0),
                            Number(
                                ((u.number(u.path(this, &["background", "width"])?))
                                    - (u.number(u.get(icon, "width")?)))
                                    / (2.0),
                            ),
                        ],
                    )?,
                )?;
                u.send(u.get(this, "content")?, "addChild", &[icon])?;
            }
        }
        let sliderpos = Number(f64::from(u.int(u.path(this, &["slider", "value"])?)));
        u.set(
            u.get(this, "_priceLabel")?,
            "cost",
            u.path(this, &["_data", "price"])?,
        )?;
        let ammount = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                ((u.number(sliderpos)) / (u.number(u.get(this, "_step")?)))
                    * (u.number(u.get(this, "_price")?)),
            )],
        )?)));
        u.set(
            u.path(this, &["_CountPrice", "textField"])?,
            "textColor",
            Number(11252921.0),
        )?;
        if u.truth(u.path(this, &["slider", "visible"])?) {
            u.send(this, "updateCostPos", &[])?;
            u.set(u.get(this, "_costLabel")?, "visible", Flag(false))?;
            u.set(u.get(this, "_CountPrice")?, "cost", ammount)?;
        } else {
            u.set(
                u.get(this, "_CountPrice")?,
                "cost",
                Number(f64::from(u.int(u.get(this, "_price")?))),
            )?;
            total_w = Number(f64::from(u.int(u.add(&[
                u.path(this, &["_CountPrice", "textField", "x"])?,
                u.path(this, &["_CountPrice", "textField", "textWidth"])?,
                u.path(this, &["_costLabel", "textWidth"])?,
                Number(8.0),
            ]))));
            u.set(
                u.get(this, "_costLabel")?,
                "x",
                Number(
                    (((u.number(u.path(this, &["background", "width"])?)) - (u.number(total_w)))
                        / (2.0))
                        - (u.number(u.get(
                            u.send(u.get(this, "_costLabel")?, "getLineMetrics", &[Number(0.0)])?,
                            "x",
                        )?)),
                ),
            )?;
            u.set(
                u.get(this, "_CountPrice")?,
                "x",
                Number(
                    (u.number(u.add(&[
                        u.path(this, &["_costLabel", "x"])?,
                        u.path(this, &["_costLabel", "width"])?,
                        Number(5.0),
                    ]))) - (u.number(u.get(
                        u.send(
                            u.path(this, &["_CountPrice", "textField"])?,
                            "getLineMetrics",
                            &[Number(0.0)],
                        )?,
                        "x",
                    )?)),
                ),
            )?;
        }
        if (!u.path(this, &["_data", "price"])?.missing())
            && (u.path(this, &["_data", "sell"])?.missing())
        {
            if u.truth(u.path(this, &["slider", "visible"])?) {
                u.set(u.get(this, "btnAccept")?, "enabled", {
                    let test = Flag(u.compare(
                        u.get(u.class("survarium.controls.PlayerInfo")?, "genericMoney")?,
                        ammount,
                        Comparison::GreaterEqual,
                    ));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(sliderpos, Number(0.0)))
                    }
                })?;
            } else {
                u.set(
                    u.get(this, "btnAccept")?,
                    "enabled",
                    Flag(u.compare(
                        u.get(u.class("survarium.controls.PlayerInfo")?, "genericMoney")?,
                        Number((1.0) * (u.number(u.get(this, "_price")?))),
                        Comparison::GreaterEqual,
                    )),
                )?;
            }
        }
        Ok(Undefined)
    }

    fn update_cost_pos(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "_CountPrice")?,
            "x",
            Number(
                (u.number(u.plus(
                    Number((u.number(u.path(this, &["background", "width"])?)) / (2.0)),
                    Number(10.0),
                ))) - (u.number(u.get(
                    u.send(
                        u.path(this, &["_CountPrice", "textField"])?,
                        "getLineMetrics",
                        &[Number(0.0)],
                    )?,
                    "x",
                )?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn update_slider_2(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut v_maxpos: Value;

        let v_money_tot = Number(f64::from(
            u.int(u.get(u.class("survarium.controls.PlayerInfo")?, "genericMoney")?) as u32,
        ));
        if u.truth(u.path(this, &["_data", "clip_size"])?) {
            u.set(this, "_step", u.path(this, &["_data", "clip_size"])?)?;
        }
        let v_max_tot: Value = if (!u.path(this, &["_data", "price"])?.missing())
            && (u.path(this, &["_data", "sell"])?.missing())
        {
            Number(u.number(
                if u.compare(u.get(this, "_price")?, Number(1.0), Comparison::Less) {
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.send(
                                u.class("Math")?,
                                "max",
                                &[
                                    Number(0.0),
                                    Number(
                                        (f64::from(u.int(Number(
                                            (f64::from(u.int(Number(
                                                (1000.0)
                                                    - (u.number(
                                                        u.path(this, &["_data", "currentCount"])?,
                                                    )),
                                            )))) / (u.number(u.get(this, "_step")?)),
                                        )))) * (u.number(u.get(this, "_step")?)),
                                    ),
                                ],
                            )?,
                            Number(
                                (u.number(u.get(
                                    u.class("survarium.messages.MessageAsk")?,
                                    "MAX_STEPS",
                                )?)) * (u.number(u.get(this, "_step")?)),
                            ),
                        ],
                    )?
                } else {
                    Number(
                        (f64::from(u.int(Number(f64::from(u.int(Number(
                            (u.number(v_money_tot)) / (u.number(u.get(this, "_price")?)),
                        )))))))
                            * (u.number(u.get(this, "_step")?)),
                    )
                },
            ))
        } else {
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.path(this, &["_data", "count"])?))
                            / (u.number(u.get(this, "_step")?)),
                    )],
                )?)) * (u.number(u.get(this, "_step")?)),
            )
        };
        let full_pocket = Flag(u.equals(
            u.path(this, &["_data", "quick_slot_item_size"])?,
            Number(2.0),
        ));
        if (u.truth(u.path(this, &["_data", "targetSlot"])?))
            && (!u.equals(u.path(this, &["_data", "targetSlot"])?, Number(100.0)))
        {
            if ((!u.path(this, &["_data", "price"])?.missing())
                && (u.path(this, &["_data", "sell"])?.missing()))
                && (u.truth(u.send(
                    u.class("survarium.constants.ProfileSlot")?,
                    "isPocket",
                    &[u.path(this, &["_data", "targetSlot"])?],
                )?))
            {
                v_maxpos = Number(u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(
                            (u.number(
                                u.get(u.class("survarium.messages.MessageAsk")?, "MAX_STEPS")?,
                            )) * (u.number(u.get(this, "_step")?)),
                        ),
                        v_max_tot,
                    ],
                )?));
            } else if u.compare(
                u.path(this, &["_data", "targetSlot"])?,
                Number(100.0),
                Comparison::Less,
            ) {
                v_maxpos = Number(u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(
                            (u.number(
                                u.get(u.class("survarium.messages.MessageAsk")?, "MAX_STEPS")?,
                            )) * (u.number(u.get(this, "_step")?)),
                        ),
                        v_max_tot,
                        if !u.path(this, &["_data", "pocket_units"])?.missing() {
                            Number(f64::from(u.int(u.path(this, &["_data", "pocket_units"])?)))
                        } else {
                            if u.truth(full_pocket) {
                                Number(1.0)
                            } else {
                                Number(f64::from(u.int(u.get(
                                    u.class("survarium.controls.PlayerInfo")?,
                                    "pocketSize",
                                )?)))
                            }
                        },
                    ],
                )?));
            } else if !(u.truth(u.path(this, &["_data", "originData"])?)) {
                v_maxpos = Number(u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(
                            (u.number(
                                u.get(u.class("survarium.messages.MessageAsk")?, "MAX_STEPS")?,
                            )) * (u.number(u.get(this, "_step")?)),
                        ),
                        v_max_tot,
                        Number(f64::from(u.int(Number(
                            ((u.number(
                                u.get(u.class("survarium.controls.PlayerInfo")?, "maxWeight")?,
                            )) - (u.number(
                                u.get(u.class("survarium.controls.PlayerInfo")?, "curWeight")?,
                            ))) / (u.number(u.path(this, &["_data", "weight"])?)),
                        )))),
                    ],
                )?));
            } else {
                v_maxpos = Number(u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(
                            (u.number(
                                u.get(u.class("survarium.messages.MessageAsk")?, "MAX_STEPS")?,
                            )) * (u.number(u.get(this, "_step")?)),
                        ),
                        v_max_tot,
                        Number(f64::from(u.int(Number(
                            (u.number(u.plus(
                                Number(
                                    (u.number(u.get(
                                        u.class("survarium.controls.PlayerInfo")?,
                                        "maxWeight",
                                    )?)) - (u.number(u.get(
                                        u.class("survarium.controls.PlayerInfo")?,
                                        "curWeight",
                                    )?)),
                                ),
                                Number(
                                    (u.number(u.path(this, &["_data", "originData", "weight"])?))
                                        * (u.number(u.path(
                                            this,
                                            &["_data", "originData", "condition_or_stack"],
                                        )?)),
                                ),
                            ))) / (u.number(u.path(this, &["_data", "weight"])?)),
                        )))),
                    ],
                )?));
            }
        } else {
            v_maxpos = Number(u.number(u.send(
                u.class("Math")?,
                "min",
                &[
                    v_max_tot,
                    Number(
                        (u.number(u.get(u.class("survarium.messages.MessageAsk")?, "MAX_STEPS")?))
                            * (u.number(u.get(this, "_step")?)),
                    ),
                ],
            )?));
        }
        v_maxpos = Number(u.number(u.send(u.class("Math")?, "max", &[Number(0.0), v_maxpos])?));
        if !u.path(this, &["_data", "sell"])?.missing() {
            u.send(
                this,
                "setSliderProp",
                &[
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            v_maxpos,
                            if !u.path(this, &["_data", "count"])?.missing() {
                                u.path(this, &["_data", "count"])?
                            } else {
                                v_maxpos
                            },
                        ],
                    )?,
                    u.get(this, "_step")?,
                ],
            )?;
        } else if !(u.truth(u.path(this, &["_data", "originData"])?)) {
            u.send(
                this,
                "setSliderProp",
                &[
                    v_maxpos,
                    u.get(this, "_step")?,
                    u.send(this, "startCount", &[v_maxpos])?,
                ],
            )?;
        } else {
            u.send(
                this,
                "setSliderProp",
                &[
                    v_maxpos,
                    u.get(this, "_step")?,
                    u.path(this, &["_data", "originData", "condition_or_stack"])?,
                ],
            )?;
        }
        let sliderpos = Number(f64::from(u.int(u.path(this, &["slider", "value"])?)));
        let ammount = Number(f64::from(u.int(Number(
            ((u.number(sliderpos)) / (u.number(u.get(this, "_step")?)))
                * (u.number(u.get(this, "_price")?)),
        ))));
        if u.truth(u.path(this, &["slider", "visible"])?) {
            u.set(u.get(this, "_CountPrice")?, "cost", ammount)?;
        } else {
            u.set(u.get(this, "_CountPrice")?, "cost", u.get(this, "_price")?)?;
        }
        if (!u.path(this, &["_data", "price"])?.missing())
            && (u.path(this, &["_data", "sell"])?.missing())
        {
            if u.truth(u.path(this, &["slider", "visible"])?) {
                u.set(u.get(this, "btnAccept")?, "enabled", {
                    let test = Flag(u.compare(v_money_tot, ammount, Comparison::GreaterEqual));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(sliderpos, Number(0.0)))
                    }
                })?;
            } else {
                u.set(
                    u.get(this, "btnAccept")?,
                    "enabled",
                    Flag(u.compare(
                        v_money_tot,
                        Number((1.0) * (u.number(u.get(this, "_price")?))),
                        Comparison::GreaterEqual,
                    )),
                )?;
            }
        }
        Ok(Undefined)
    }

    fn start_count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let max = Number(u.number(Value::arg(args, 0)));

        let category = u.path(this, &["_data", "category"])?;
        let consumable = Flag(u.truth({
            let test = {
                let test = Flag(u.equals(category, Number(10.0)));
                if u.truth(test) {
                    test
                } else {
                    Flag(u.equals(category, Number(11.0)))
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(category, Number(24.0)))
            }
        }));
        if (((u.path(this, &["_data", "price"])?.missing())
            || (!(u.truth(u.path(this, &["_data", "is_stack"])?))))
            || (!(u.truth(consumable))))
            || (u.equals(
                u.path(this, &["_data", "quick_slot_item_size"])?,
                Number(2.0),
            ))
        {
            return Ok(Number(0.0));
        }
        Ok(Number(f64::from(u.int(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                u.get(
                    u.class("survarium.messages.MessageAsk")?,
                    "CONSUMABLE_START_COUNT",
                )?,
                max,
            ],
        )?) as u32))) as u32)))
    }

    fn clean_up(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = args.first().copied().unwrap_or(Null);
        u.base_send(this, "survarium.messages.MessageAccept", "cleanUp", &[e])?;
        u.send(
            u.get(this, "content")?,
            "removeChild",
            &[u.send(u.get(this, "content")?, "getChildAt", &[Number(0.0)])?],
        )?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.messages.MessageAccept",
            "onMessageAccept",
            &[],
        )?;
        if u.truth(u.path(this, &["slider", "visible"])?) {
            u.set(
                u.get(this, "_data")?,
                "count",
                Number(f64::from(u.int(Number(f64::from(u.int(Number(
                    (u.number(u.path(this, &["slider", "value"])?))
                        / (u.number(u.get(this, "_step")?)),
                )) as u32))) as u32)),
            )?;
        } else {
            u.set(
                u.get(this, "_data")?,
                "count",
                Number(f64::from(u.int(Number(1.0)) as u32)),
            )?;
        }
        if u.equals(u.path(this, &["_data", "sourceSlot"])?, Number(300.0)) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("buy_shop_item"),
                    Number(f64::from(u.int(u.path(this, &["_data", "uid"])?) as u32)),
                ],
            )?;
        } else if u.equals(u.path(this, &["_data", "targetSlot"])?, Number(100.0)) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("buy_ok_clicked"),
                    u.path(this, &["_data", "uid"])?,
                    Number(f64::from(u.int(u.path(this, &["_data", "count"])?) as u32)),
                    Number(f64::from(u.int(u.path(this, &["_data", "seller"])?) as u32)),
                    Flag(false),
                ],
            )?;
        }
        if u.truth(u.path(this, &["_data", "onYes"])?) {
            u.send(u.get(this, "_data")?, "onYes", &[u.get(this, "_data")?])?;
        }
        let ids = u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "bought",
            &[u.get(this, "_data")?],
        )?;
        if u.is(u.path(this, &["_data", "onBought"])?, u.class("Function")?) {
            u.send(u.get(this, "_data")?, "onBought", &[ids])?;
        }
        u.set(u.get(this, "_data")?, "onBought", Null)?;
        u.set(u.get(this, "_data")?, "onYes", Null)?;
        u.set(u.get(this, "_data")?, "icon", Null)?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MAX_STEPS", Number(100.0))?;
        u.set(this, "CONSUMABLE_START_COUNT", Number(30.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_step", Number(1.0))?;
        u.set(this, "_price", Number(1.0))?;
        u.set(
            this,
            "slider",
            u.construct(u.class("OptionStepperBtn")?, &[])?,
        )?;
        u.set(
            this,
            "_windowLabel",
            u.construct(u.class("TextField")?, &[])?,
        )?;
        u.set(this, "_ItemLabel", u.construct(u.class("TextField")?, &[])?)?;
        u.set(
            this,
            "_CountLabel",
            u.construct(u.class("TextField")?, &[])?,
        )?;
        u.set(this, "_costLabel", u.construct(u.class("TextField")?, &[])?)?;
        u.set(
            this,
            "_CountPrice",
            u.construct(u.class("SrvCostLabelShared")?, &[])?,
        )?;
        u.set(
            this,
            "_priceLabel",
            u.construct(u.class("SrvCostLabelShared")?, &[])?,
        )?;
        u.set(this, "content", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            this,
            "_CountLabel2",
            u.construct(u.class("TextField")?, &[])?,
        )?;
        u.set(
            this,
            "background",
            u.construct(u.class("MessageSmallBackground")?, &[])?,
        )?;
        u.base_init(this, "survarium.messages.MessageAccept", &[])?;
        u.send(this, "addChild", &[u.get(this, "background")?])?;
        u.set(u.get(this, "background")?, "width", Number(287.0))?;
        u.set(u.get(this, "background")?, "height", Number(215.0))?;
        u.set(u.get(this, "content")?, "x", Number(0.0))?;
        u.set(u.get(this, "content")?, "y", Number(10.0))?;
        u.set(
            this,
            "btnClose",
            u.construct(u.class("CloseButtonDef")?, &[])?,
        )?;
        u.send(
            u.get(this, "btnClose")?,
            "setActualSize",
            &[Number(33.0), Number(33.0)],
        )?;
        u.set(
            u.get(this, "btnClose")?,
            "x",
            Number(
                ((u.number(u.path(this, &["background", "width"])?))
                    - (u.number(u.path(this, &["btnClose", "width"])?)))
                    - (5.0),
            ),
        )?;
        u.set(u.get(this, "btnClose")?, "y", Number(5.0))?;
        u.set(
            u.get(this, "slider")?,
            "x",
            u.plus(
                Number(
                    ((u.number(u.path(this, &["background", "width"])?))
                        - (u.number(u.path(this, &["slider", "width"])?)))
                        / (2.0),
                ),
                Number(2.0),
            ),
        )?;
        u.set(
            u.get(this, "slider")?,
            "y",
            Number((u.number(u.path(this, &["background", "height"])?)) - (93.0)),
        )?;
        u.send(this, "addChild", &[u.get(this, "content")?])?;
        u.set(u.get(this, "slider")?, "editable", Flag(true))?;
        let filters = u.list(&[u.construct(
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
        _ = u.construct(
            u.class("TextFormat")?,
            &[
                u.text("Calibri"),
                Number(16.0),
                Number(10794161.0),
                Flag(true),
            ],
        )?;
        let fr_label_centered = u.construct(
            u.class("TextFormat")?,
            &[
                u.text("Calibri"),
                Number(16.0),
                Number(10794161.0),
                Flag(true),
            ],
        )?;
        u.set(
            fr_label_centered,
            "align",
            u.get(u.class("TextFormatAlign")?, "CENTER")?,
        )?;
        let fr_label_bold = u.construct(
            u.class("TextFormat")?,
            &[
                u.text("Calibri"),
                Number(20.0),
                Number(13162969.0),
                Flag(true),
                Null,
                Null,
                Null,
                Null,
                u.get(u.class("TextFormatAlign")?, "CENTER")?,
            ],
        )?;
        let offset = Number(f64::from(u.int(Number(10.0))));
        u.set(u.get(this, "_ItemLabel")?, "x", Number(0.0))?;
        u.set(u.get(this, "_ItemLabel")?, "y", Number(90.0))?;
        u.set(
            u.get(this, "_ItemLabel")?,
            "width",
            u.path(this, &["background", "width"])?,
        )?;
        u.set(
            u.get(this, "_ItemLabel")?,
            "defaultTextFormat",
            fr_label_centered,
        )?;
        u.set(u.get(this, "_ItemLabel")?, "filters", filters)?;
        u.set(u.get(this, "_ItemLabel")?, "selectable", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "_ItemLabel")?])?;
        u.set(u.get(this, "_windowLabel")?, "x", Number(0.0))?;
        u.set(u.get(this, "_windowLabel")?, "y", Number(4.0))?;
        u.set(
            u.get(this, "_windowLabel")?,
            "width",
            u.path(this, &["background", "width"])?,
        )?;
        u.set(
            u.get(this, "_windowLabel")?,
            "defaultTextFormat",
            fr_label_bold,
        )?;
        u.set(u.get(this, "_windowLabel")?, "filters", filters)?;
        u.set(u.get(this, "_windowLabel")?, "selectable", Flag(false))?;
        let mut tx_f = u.construct(
            u.class("TextFormat")?,
            &[
                u.text("Calibri"),
                Number(14.0),
                Number(5921629.0),
                Flag(true),
            ],
        )?;
        u.set(tx_f, "align", u.get(u.class("TextFormatAlign")?, "RIGHT")?)?;
        u.set(u.get(this, "_costLabel")?, "x", Number(4.0))?;
        u.set(
            u.get(this, "_costLabel")?,
            "width",
            Number(((u.number(u.path(this, &["background", "width"])?)) / (2.0)) - (8.0)),
        )?;
        u.set(u.get(this, "_costLabel")?, "defaultTextFormat", tx_f)?;
        u.send(this, "addChild", &[u.get(this, "_costLabel")?])?;
        tx_f = u.construct(
            u.class("TextFormat")?,
            &[
                u.text("Calibri"),
                Number(21.0),
                Number(10794161.0),
                Flag(true),
            ],
        )?;
        u.set(tx_f, "align", u.get(u.class("TextFormatAlign")?, "LEFT")?)?;
        u.set(
            u.get(this, "_CountPrice")?,
            "y",
            u.plus(u.path(this, &["slider", "y"])?, Number(2.0)),
        )?;
        u.set(
            u.get(this, "_costLabel")?,
            "y",
            u.plus(u.path(this, &["_CountPrice", "y"])?, Number(2.0)),
        )?;
        u.set(u.get(this, "_costLabel")?, "selectable", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "_CountPrice")?])?;
        tx_f = u.construct(
            u.class("TextFormat")?,
            &[u.text("Calibri"), Number(16.0), Number(16777215.0)],
        )?;
        u.set(u.get(this, "_CountLabel")?, "x", Number(67.0))?;
        u.set(u.get(this, "_CountLabel")?, "y", Number(31.0))?;
        u.set(u.get(this, "_CountLabel")?, "width", Number(108.0))?;
        u.set(u.get(this, "_CountLabel")?, "height", Number(24.0))?;
        u.set(u.get(this, "_CountLabel")?, "defaultTextFormat", tx_f)?;
        u.set(u.get(this, "_CountLabel")?, "filters", filters)?;
        u.set(u.get(this, "_CountLabel")?, "selectable", Flag(false))?;
        tx_f = u.construct(
            u.class("TextFormat")?,
            &[u.text("Calibri"), Number(11.0), Number(16777215.0)],
        )?;
        u.set(u.get(this, "_CountLabel2")?, "x", Number(67.0))?;
        u.set(u.get(this, "_CountLabel2")?, "y", Number(153.0))?;
        u.set(u.get(this, "_CountLabel2")?, "width", Number(108.0))?;
        u.set(u.get(this, "_CountLabel2")?, "height", Number(18.0))?;
        u.set(u.get(this, "_CountLabel2")?, "defaultTextFormat", tx_f)?;
        u.set(u.get(this, "_CountLabel2")?, "filters", filters)?;
        u.set(u.get(this, "_CountLabel2")?, "selectable", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "_CountLabel2")?])?;
        u.set(u.path(this, &["slider", "icon"])?, "visible", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "slider")?])?;
        u.set(u.get(this, "_CountPrice")?, "moveIcon", Flag(true))?;
        u.set(u.get(this, "_priceLabel")?, "moveIcon", Flag(true))?;
        u.set(
            u.get(this, "btnAccept")?,
            "width",
            u.set(
                u.get(this, "btnCancel")?,
                "width",
                Number(
                    (u.number(u.plus(
                        Number(
                            (u.number(u.path(this, &["background", "width"])?))
                                - ((u.number(offset)) * (3.0)),
                        ),
                        Number(6.0),
                    ))) / (2.0),
                ),
            )?,
        )?;
        u.set(u.get(this, "btnAccept")?, "x", offset)?;
        u.set(
            u.get(this, "btnAccept")?,
            "y",
            Number(
                (((u.number(u.path(this, &["background", "height"])?))
                    - (u.number(u.path(this, &["btnAccept", "height"])?)))
                    - (u.number(offset)))
                    - (2.0),
            ),
        )?;
        u.send(this, "addChild", &[u.get(this, "btnAccept")?])?;
        u.set(
            u.get(this, "btnCancel")?,
            "x",
            Number(
                ((u.number(u.path(this, &["background", "width"])?))
                    - (u.number(u.path(this, &["btnCancel", "width"])?)))
                    - (u.number(offset)),
            ),
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "y",
            u.path(this, &["btnAccept", "y"])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "btnCancel")?])?;
        Ok(Undefined)
    }
}

pub mod message_ask_invite {
    use super::*;
    pub const MESSAGE_ASK_INVITE: Panel = Panel {
        name: "survarium.messages.MessageAskInvite",
        base: "survarium.messages.MessageAccept",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldName", Kind::Reference),
            Field("textField", Kind::Reference),
            Field("btnHide", Kind::Reference),
            Field("background", Kind::Reference),
            Field("messageId", Kind::Uint),
            Field("messageType", Kind::Uint),
            Method("setMessageData", set_message_data),
            Method("hideMe", hide_me),
            Method("cancelByEsc", cancel_by_esc),
            Method("configUI", config_ui),
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: None,
    };

    fn set_message_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        let message_data = Value::arg(args, 1);

        u.base_send(
            this,
            "survarium.messages.MessageAccept",
            "setMessageData",
            &[id, message_data],
        )?;
        if !(u.truth(message_data)) {
            return Ok(Undefined);
        }
        u.set(this, "messageId", u.get(message_data, "id")?)?;
        u.set(this, "messageType", u.get(message_data, "type")?)?;
        u.set(u.get(this, "textFieldName")?, "multiline", Flag(true))?;
        let name_format = u.send(u.get(this, "textFieldName")?, "getTextFormat", &[])?;
        u.set(name_format, "leading", Number(0.0))?;
        u.set(
            u.get(this, "textFieldName")?,
            "defaultTextFormat",
            name_format,
        )?;
        u.set(
            u.get(this, "textFieldName")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(
            u.get(this, "textFieldName")?,
            "text",
            u.get(message_data, "name")?,
        )?;
        u.set(
            u.get(this, "textField")?,
            "text",
            u.get(message_data, "text")?,
        )?;
        if (u.compare(
            u.path(this, &["textField", "numLines"])?,
            Number(1.0),
            Comparison::Greater,
        )) || (u.equals(u.path(this, &["textField", "text"])?, u.text("")))
        {
            u.set(
                u.get(this, "textFieldName")?,
                "y",
                u.add(&[
                    u.path(this, &["textField", "y"])?,
                    u.path(this, &["textField", "textHeight"])?,
                    Number(5.0),
                ]),
            )?;
            u.set(
                u.get(this, "btnAccept")?,
                "y",
                u.set(
                    u.get(this, "btnCancel")?,
                    "y",
                    u.add(&[
                        u.path(this, &["textFieldName", "y"])?,
                        u.path(this, &["textFieldName", "textHeight"])?,
                        Number(12.0),
                    ]),
                )?,
            )?;
            u.set(
                u.get(this, "background")?,
                "height",
                u.add(&[
                    u.path(this, &["btnAccept", "y"])?,
                    u.path(this, &["btnAccept", "height"])?,
                    Number(8.0),
                ]),
            )?;
        }
        u.set(
            u.get(this, "btnAccept")?,
            "enabled",
            u.get(message_data, "acceptable")?,
        )?;
        Ok(Undefined)
    }

    fn hide_me(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.messages.MessageAccept",
            "onMessageCancel",
            &[],
        )?;
        Ok(Undefined)
    }

    fn cancel_by_esc(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "hideMe", &[Null])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageAccept", "configUI", &[])?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "btnAccept")?, u.text("confirm")],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "btnCancel")?, u.text("cancel")],
        )?;
        u.send(
            u.get(this, "btnHide")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "hideMe")?],
        )?;
        Ok(Undefined)
    }

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("important_message_read"),
                u.get(this, "messageId")?,
                Number(f64::from(u.int(Number(1.0)) as u32)),
                u.get(this, "messageType")?,
            ],
        )?;
        u.base_send(
            this,
            "survarium.messages.MessageAccept",
            "onMessageCancel",
            &[],
        )?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("important_message_read"),
                u.get(this, "messageId")?,
                Number(0.0),
                u.get(this, "messageType")?,
            ],
        )?;
        u.base_send(
            this,
            "survarium.messages.MessageAccept",
            "onMessageAccept",
            &[],
        )?;
        Ok(Undefined)
    }
}

pub mod message_ask_relocate {
    use super::*;
    pub const MESSAGE_ASK_RELOCATE: Panel = Panel {
        name: "survarium.messages.MessageAskRelocate",
        base: "survarium.messages.MessageAsk",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("configUI", config_ui),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageAsk", "configUI", &[])?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "btnAccept")?, u.text("relocate")],
        )?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?],
        )?;
        if u.truth(u.path(this, &["slider", "visible"])?) {
            u.set(
                u.get(this, "_data")?,
                "count",
                u.path(this, &["slider", "value"])?,
            )?;
        } else {
            u.set(u.get(this, "_data")?, "count", Number(1.0))?;
        }
        let count = Number(f64::from(u.int(u.path(this, &["_data", "count"])?) as u32));
        let v_relocate_array = u.list(&[u.send(
            u.class("survarium.data.Relocation")?,
            "move",
            &[
                u.path(this, &["_data", "profile"])?,
                u.path(this, &["_data", "id"])?,
                u.path(this, &["_data", "dict_id"])?,
                u.path(this, &["_data", "sourceSlot"])?,
                u.path(this, &["_data", "targetSlot"])?,
                count,
            ],
        )?]);
        u.send(u.get(this, "_data")?, "onOK", &[v_relocate_array])?;
        u.set(u.get(this, "_data")?, "onOK", Null)?;
        u.set(this, "_data", Null)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.messages.MessageAsk", &[])?;
        u.set(u.get(this, "_CountPrice")?, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod message_ask_sell {
    use super::*;
    pub const MESSAGE_ASK_SELL: Panel = Panel {
        name: "survarium.messages.MessageAskSell",
        base: "survarium.messages.MessageAsk",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_warned", Kind::Boolean),
            Method("onSliderUpdate", on_slider_update),
            Method("configUI", config_ui),
            Method("setMessageData", set_message_data),
            Method("warnPresets", warn_presets),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: None,
    };

    fn on_slider_update(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut pos_2 = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                u.path(this, &["slider", "value"])?,
                u.path(this, &["_data", "count"])?,
            ],
        )?));
        if u.compare(
            pos_2,
            u.path(this, &["slider", "maximum"])?,
            Comparison::Greater,
        ) {
            pos_2 = Number(u.number(u.path(this, &["slider", "maximum"])?));
        }
        let sliderpos = Number(f64::from(u.int(pos_2)));
        let ammount = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                ((u.number(sliderpos)) / (u.number(u.get(this, "_step")?)))
                    * (u.number(u.get(this, "_price")?)),
            )],
        )?)));
        u.set(
            u.get(this, "_CountPrice")?,
            "cost",
            u.string(Number(f64::from(u.int(ammount)))),
        )?;
        let mut to_add = u.text("");
        if u.compare(
            Number((u.number(pos_2)) - (u.number(sliderpos))),
            Number(0.0),
            Comparison::Greater,
        ) {
            to_add = u.coerce(
                u.add(&[
                    u.text(" + "),
                    Number(f64::from(u.int(Number(
                        ((u.number(pos_2)) * (u.number(u.get(this, "_step")?)))
                            - ((u.number(sliderpos)) * (u.number(u.get(this, "_step")?))),
                    )))),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("item_piece_postfix")],
                    )?,
                ]),
                Kind::String,
            );
        }
        if u.compare(u.get(this, "_step")?, Number(1.0), Comparison::Greater) {
            u.set(
                u.get(this, "_CountLabel")?,
                "text",
                u.plus(u.text("x"), u.send(u.get(this, "_step")?, "toString", &[])?),
            )?;
            u.set(u.get(this, "_CountLabel2")?, "text", to_add)?;
        } else {
            u.set(
                u.get(this, "_CountLabel")?,
                "text",
                u.plus(
                    u.send(sliderpos, "toString", &[])?,
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("item_piece_postfix")],
                    )?,
                ),
            )?;
        }
        if u.equals(pos_2, Number(0.0)) {
            u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        } else {
            u.set(u.get(this, "btnAccept")?, "enabled", Flag(true))?;
        }
        if u.truth(u.path(this, &["slider", "visible"])?) {
            u.send(this, "updateCostPos", &[])?;
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageAsk", "configUI", &[])?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[u.get(this, "_windowLabel")?, u.text("sell")],
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("sell")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(u.get(this, "_CountLabel2")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn set_message_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        let message_data = Value::arg(args, 1);
        u.base_send(
            this,
            "survarium.messages.MessageAsk",
            "setMessageData",
            &[id, message_data],
        )?;
        u.send(this, "warnPresets", &[])?;
        Ok(Undefined)
    }

    fn warn_presets(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut child: Value;
        let text = u.coerce(
            if (!u.get(this, "_data")?.missing()) && (!(u.truth(u.get(this, "_warned")?))) {
                u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "sellWarning",
                    &[Number(f64::from(
                        u.int(u.path(this, &["_data", "id"])?) as u32
                    ))],
                )?
            } else {
                u.text("")
            },
            Kind::String,
        );
        if u.equals(text, u.text("")) {
            return Ok(Undefined);
        }
        u.set(this, "_warned", Flag(true))?;
        let warning = u.construct(u.class("TextField")?, &[])?;
        let format = u.construct(
            u.class("TextFormat")?,
            &[
                u.text("Calibri"),
                Number(14.0),
                Number(16763904.0),
                Flag(true),
            ],
        )?;
        u.set(
            format,
            "align",
            u.get(u.class("TextFormatAlign")?, "CENTER")?,
        )?;
        u.set(warning, "defaultTextFormat", format)?;
        u.set(warning, "multiline", Flag(true))?;
        u.set(warning, "wordWrap", Flag(true))?;
        u.set(warning, "selectable", Flag(false))?;
        u.set(warning, "mouseEnabled", Flag(false))?;
        u.set(
            warning,
            "filters",
            u.list(&[u.construct(
                u.class("DropShadowFilter")?,
                &[
                    Number(2.0),
                    Number(45.0),
                    Number(0.0),
                    Number(1.0),
                    Number(3.0),
                    Number(3.0),
                ],
            )?]),
        )?;
        u.set(warning, "x", Number(10.0))?;
        u.set(
            warning,
            "width",
            Number((u.number(u.path(this, &["background", "width"])?)) - (20.0)),
        )?;
        u.set(warning, "text", text)?;
        let high = Number(u.number(u.plus(
            u.send(u.class("Math")?, "ceil", &[u.get(warning, "textHeight")?])?,
            Number(4.0),
        )));
        u.set(warning, "height", high)?;
        u.set(
            u.get(this, "_ItemLabel")?,
            "text",
            u.string(u.path(this, &["_data", "name"])?),
        )?;
        let below = Number(u.number(u.plus(u.path(this, &["_ItemLabel", "y"])?, Number(18.0))));
        let name_end = Number(u.number(u.add(&[
            u.path(this, &["_ItemLabel", "y"])?,
            u.send(
                u.class("Math")?,
                "ceil",
                &[u.path(this, &["_ItemLabel", "textHeight"])?],
            )?,
            Number(2.0),
        ])));
        let top = Number(u.number(u.path(this, &["slider", "y"])?));
        let room = Number(u.number(u.plus(high, Number(6.0))));
        let mut i = Number(0.0);

        while u.compare(i, u.get(this, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            child = u.send(this, "getChildAt", &[i])?;
            if ((!u.equals(child, u.get(this, "background")?))
                && (!u.equals(child, u.get(this, "content")?)))
                && (u.compare(u.get(child, "y")?, below, Comparison::GreaterEqual))
            {
                {
                    let target_obj = child;
                    u.set(target_obj, "y", u.plus(u.get(target_obj, "y")?, room))?
                };
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        {
            let target_obj = u.get(this, "background")?;
            u.set(
                target_obj,
                "height",
                u.plus(u.get(target_obj, "height")?, room),
            )?
        };
        u.set(
            warning,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[u.plus(
                    name_end,
                    Number(
                        (((u.number(u.plus(top, room))) - (u.number(name_end))) - (u.number(high)))
                            / (2.0),
                    ),
                )],
            )?,
        )?;
        u.send(this, "addChild", &[warning])?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?],
        )?;
        let mut pos_2 = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                u.path(this, &["slider", "value"])?,
                u.path(this, &["_data", "count"])?,
            ],
        )?));
        if u.compare(
            pos_2,
            u.path(this, &["slider", "maximum"])?,
            Comparison::Greater,
        ) {
            pos_2 = Number(u.number(u.path(this, &["slider", "maximum"])?));
        }
        if u.truth(u.path(this, &["slider", "visible"])?) {
            u.set(
                u.get(this, "_data")?,
                "count",
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(pos_2)) / (u.number(u.get(this, "_step")?)),
                    )],
                )?,
            )?;
        } else {
            u.set(u.get(this, "_data")?, "count", Number(1.0))?;
        }
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "sell",
            &[
                Number(f64::from(u.int(u.path(this, &["_data", "id"])?) as u32)),
                Number(f64::from(u.int(u.path(this, &["_data", "count"])?) as u32)),
                Number(u.number(u.path(this, &["_data", "price"])?)),
                Flag(u.truth(u.path(this, &["_data", "is_stack"])?)),
                Number(f64::from(
                    u.int(u.path(this, &["_data", "clip_size"])?) as u32
                )),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod message_base {
    use super::*;
    pub const MESSAGE_BASE: Panel = Panel {
        name: "survarium.messages.MessageBase",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("closable", Kind::Boolean),
            Field("_id", Kind::Int),
            Field("_data", Kind::Reference),
            Method("getMessageId", get_message_id),
            Method("setMessageData", set_message_data),
            Method("getMessageData", get_message_data),
            Read("scale", get_scale),
            Write("scale", set_scale),
            Method("cancelByEsc", cancel_by_esc),
            Method("cleanUp", clean_up),
            Method("toString", to_string),
        ],
        start: None,
        create: Some(build),
    };

    fn get_message_id(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_id")?))))
    }

    fn set_message_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        let message_data = Value::arg(args, 1);
        u.set(this, "_id", id)?;
        u.set(this, "_data", message_data)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_message_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn get_scale(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "actualScaleX")?)))
    }

    fn set_scale(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(this, "setActualScale", &[value, value])?;
        Ok(Undefined)
    }

    fn cancel_by_esc(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "close",
            &[u.get(this, "_id")?],
        )?;
        Ok(Undefined)
    }

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "cleanUp")?,
            ],
        )?;
        u.set(this, "_data", Null)?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("MessageWidnow_"),
                u.get(this, "_id")?,
                u.text(" "),
                u.get(this, "name")?,
            ]),
            Kind::String,
        ))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "closable", Flag(true))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "cleanUp")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod message_box {
    use super::*;
    pub const MESSAGE_BOX: Panel = Panel {
        name: "survarium.messages.MessageBox",
        base: "survarium.messages.MessageNoClose",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_enter", Kind::Reference),
            Method("cleanUp", clean_up),
            Method("close", close),
            Method("cancelByEsc", cancel_by_esc),
            Method("handleInput", handle_input),
            Method("resize", resize),
        ],
        start: None,
        create: Some(build),
    };

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageNoClose", "cleanUp", &[])?;
        u.send(
            u.get(this, "_enter")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "close")?,
            ],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[u.text("input"), u.get(this, "handleInput")?],
        )?;
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "close",
            &[u.get(this, "_id")?],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("system_message_ok_clicked"), u.get(this, "_id")?],
        )?;
        Ok(Undefined)
    }

    fn cancel_by_esc(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                0
            } else {
                1
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyUp")) {
                    u.send(this, "close", &[])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            u.path(this, &["_message", "height"])?,
            Number(400.0),
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_message")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            )?;
            u.set(u.get(this, "_message")?, "height", Number(400.0))?;
        } else {
            u.set(
                u.get(this, "_message")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
            )?;
        }
        let offset = Number(f64::from(u.int(Number(23.0)) as u32));
        u.set(
            u.get(this, "_body")?,
            "height",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.add(&[
                        u.path(this, &["_message", "height"])?,
                        Number((u.number(u.get(this, "textOffset")?)) * (2.0)),
                        u.path(this, &["_enter", "height"])?,
                        offset,
                    ]),
                    Number(80.0),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "_enter")?,
            "x",
            Number(
                ((u.number(u.path(this, &["_body", "width"])?))
                    - (u.number(u.path(this, &["_enter", "width"])?)))
                    / (2.0),
            ),
        )?;
        u.set(
            u.get(this, "_enter")?,
            "y",
            Number(
                ((u.number(u.path(this, &["_body", "height"])?))
                    - (u.number(u.path(this, &["_enter", "height"])?)))
                    - (10.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_enter",
            u.construct(u.class("SrvButtonSkinned")?, &[])?,
        )?;
        u.base_init(this, "survarium.messages.MessageNoClose", &[])?;
        u.send(this, "addChild", &[u.get(this, "_enter")?])?;
        u.set(u.get(this, "_enter")?, "label", u.text("OK"))?;
        u.send(
            u.get(this, "_enter")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "close")?],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(this, "tabChildren", Flag(false))?;
        u.set(this, "focusable", Flag(true))?;
        Ok(Undefined)
    }
}

pub mod message_craft_item {
    use super::*;
    pub const MESSAGE_CRAFT_ITEM: Panel = Panel {
        name: "survarium.messages.MessageCraftItem",
        base: "survarium.messages.MessageAccept",
        interfaces: &[],
        shared: &[
            Field("_regularCostArray", Kind::Reference),
            Field("_regularCost", Kind::Uint),
            Method("setCraftRegularCost", set_craft_regular_cost),
        ],
        instance: &[
            Field("_price", Kind::Reference),
            Field("background", Kind::Reference),
            Field("buttonsBack", Kind::Reference),
            Field("dragItemSlot1", Kind::Reference),
            Field("dragItemSlot2", Kind::Reference),
            Field("dragItemSlot3", Kind::Reference),
            Field("lockBackground", Kind::Reference),
            Field("rerollContainer", Kind::Reference),
            Field("wheels", Kind::Reference),
            Field("corners", Kind::Reference),
            Field("craftTimer", Kind::Reference),
            Field("checkBoxRegularCost", Kind::Reference),
            Field("checkBoxPremiumCost", Kind::Reference),
            Field("labelText", Kind::Reference),
            Field("labelSuccessChance", Kind::Reference),
            Field("labelFailChance", Kind::Reference),
            Field("labelRegularMoney", Kind::Reference),
            Field("labelGoldMoney", Kind::Reference),
            Field("successChanceRegular", Kind::Reference),
            Field("failChanceRegular", Kind::Reference),
            Field("successChanceGold", Kind::Reference),
            Field("failChanceGold", Kind::Reference),
            Field("decriptionLabel", Kind::Reference),
            Field("_matchState", Kind::Int),
            Field("_craftAvailable", Kind::Boolean),
            Field("labelNewModifier", Kind::Reference),
            Field("newModiferRenderer", Kind::Reference),
            Method("setMatchState", set_match_state),
            Method("cleanUp", clean_up),
            Method("configUI", config_ui),
            Method("removeChancePanel", remove_chance_panel),
            Method("updateLayout", update_layout),
            Method("onPaperDollSlot", on_paper_doll_slot),
            Method("updateCraftChance", update_craft_chance),
            Method("onDrag", on_drag),
            Method("checkAcceptButton", check_accept_button),
            Method("acceptsResult", accepts_result),
            Method("fillCraftedItem", fill_crafted_item),
            Method("dropItem", drop_item),
            Method("swapItems", swap_items),
            Method("onWrongModifiers", on_wrong_modifiers),
            Method("lockWindow", lock_window),
            Method("onMessageAccept", on_message_accept),
            Method("offerContinue", offer_continue),
            Method("onContinue", on_continue),
            Method("compareWith", compare_with),
            Field("_possible", Kind::Reference),
            Method("onPossibleOver", on_possible_over),
            Method("onPossibleOut", on_possible_out),
            Method("hideSlotted", hide_slotted),
            Method("onSlotOver", on_slot_over),
            Method("onSlotOut", on_slot_out),
            Field("_slotDownX", Kind::Number),
            Field("_slotDownY", Kind::Number),
            Method("onSlotDown", on_slot_down),
            Method("onSlotClick", on_slot_click),
            Method("slotCompareWith", slot_compare_with),
            Method("holds", holds),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_craft_regular_cost(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let costs = Value::arg(args, 0);
        u.set(this, "_regularCostArray", costs)?;
        Ok(Undefined)
    }

    fn set_match_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let match_state = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut slot_item: Value;
        let mut removed_equipped: Value;
        u.set(this, "_matchState", match_state)?;
        if !(u.truth(u.get(this, "parent")?)) {
            return Ok(Undefined);
        }
        if (u.equals(u.get(this, "_matchState")?, Number(1.0)))
            && (!(u.truth(u.path(this, &["dragItemSlot3", "visible"])?)))
        {
            removed_equipped = Flag(false);
            slot_item = u.path(this, &["dragItemSlot1", "data"])?;
            if (u.truth(slot_item)) && (u.truth(u.get(slot_item, "equipped")?)) {
                removed_equipped = Flag(true);
                u.set(u.get(this, "dragItemSlot1")?, "data", Null)?;
            }
            slot_item = u.path(this, &["dragItemSlot2", "data"])?;
            if (u.truth(slot_item)) && (u.truth(u.get(slot_item, "equipped")?)) {
                removed_equipped = Flag(true);
                u.set(u.get(this, "dragItemSlot2")?, "data", Null)?;
            }
            if u.equals(removed_equipped, Flag(true)) {
                u.send(
                    u.class("survarium.controls.Message")?,
                    "showMessage",
                    &[
                        u.text("ok"),
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("craft_message_equipped_item")],
                        )?,
                    ],
                )?;
            }
            u.send(this, "hideSlotted", &[])?;
        }
        Ok(Undefined)
    }

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_possible")?) {
            u.send(u.get(this, "_possible")?, "dispose", &[])?;
        }
        u.base_send(this, "survarium.messages.MessageAccept", "cleanUp", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageAccept", "configUI", &[])?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_item_craft")],
            )?,
        )?;
        u.set(u.get(this, "background")?, "height", Number(415.0))?;
        {
            let target_obj = u.get(this, "rerollContainer")?;
            u.set(
                target_obj,
                "y",
                u.plus(u.get(target_obj, "y")?, Number(1.0)),
            )?
        };
        u.send(this, "removeChancePanel", &[])?;
        u.send(this, "updateLayout", &[])?;
        u.set(this, "tabEnabled", Flag(true))?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                this,
                "_price",
                u.construct(
                    u.class("survarium.controls.SilverPrice")?,
                    &[
                        u.get(this, "checkBoxRegularCost")?,
                        u.plus(
                            u.path(this, &["background", "x"])?,
                            Number((u.number(u.path(this, &["background", "width"])?)) / (2.0)),
                        ),
                    ],
                )?,
            )?;
            u.set(
                u.get(this, "background")?,
                "height",
                u.path(this, &["_price", "windowHeight"])?,
            )?;
            u.send(this, "updateLayout", &[])?;
            u.send(this, "lockWindow", &[Flag(false)])?;
            u.set(u.get(this, "craftTimer")?, "visible", Flag(false))?;
            u.set(u.get(this, "newModiferRenderer")?, "visible", Flag(false))?;
            u.set(u.get(this, "labelNewModifier")?, "visible", Flag(false))?;
            u.send(
                u.class("scaleform.gfx.TextFieldEx")?,
                "setVerticalAlign",
                &[u.get(this, "decriptionLabel")?, u.text("center")],
            )?;
            if u.truth(u.get(this, "dragItemSlot1")?) {
                u.set(
                    u.get(this, "dragItemSlot1")?,
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("item_craft_main_slot")],
                    )?,
                )?;
            }
            if u.truth(u.get(this, "dragItemSlot2")?) {
                u.set(
                    u.get(this, "dragItemSlot2")?,
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("item_craft_donor_slot")],
                    )?,
                )?;
            }
            u.set(u.get(this, "dragItemSlot1")?, "dragEnabled", Flag(true))?;
            u.set(
                u.get(this, "labelText")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("item_craft_label")],
                )?,
            )?;
            u.set(u.get(this, "labelGoldMoney")?, "visible", Flag(false))?;
            u.set(u.get(this, "successChanceGold")?, "visible", Flag(false))?;
            u.set(u.get(this, "failChanceGold")?, "visible", Flag(false))?;
            u.set(u.get(this, "checkBoxPremiumCost")?, "visible", Flag(false))?;
            u.set(u.get(this, "dragItemSlot1")?, "selected", Flag(false))?;
            u.set(u.get(this, "dragItemSlot2")?, "selected", Flag(false))?;
            u.set(u.get(this, "dragItemSlot3")?, "selected", Flag(false))?;
            u.set(u.get(this, "dragItemSlot2")?, "data", Null)?;
            u.send(
                u.get(this, "dragItemSlot1")?,
                "addEventListener",
                &[u.text("dropedIn"), u.get(this, "onPaperDollSlot")?],
            )?;
            u.send(
                u.get(this, "dragItemSlot2")?,
                "addEventListener",
                &[u.text("dropedIn"), u.get(this, "onPaperDollSlot")?],
            )?;
            u.send(
                u.get(this, "dragItemSlot1")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "onSlotOver")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot2")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "onSlotOver")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot1")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "onSlotOut")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot2")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "onSlotOut")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot1")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onSlotDown")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot2")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onSlotDown")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot1")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onSlotClick")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot2")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onSlotClick")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot1")?,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("dropedIn")])?],
            )?;
            if !(u.truth(u.get(this, "_possible")?)) {
                u.set(
                    this,
                    "_possible",
                    u.construct(u.class("survarium.item.PossibleModifiers")?, &[])?,
                )?;
            }
            u.send(
                u.get(this, "dragItemSlot1")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "onPossibleOver")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot3")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "onPossibleOver")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot1")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "onPossibleOut")?,
                ],
            )?;
            u.send(
                u.get(this, "dragItemSlot3")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "onPossibleOut")?,
                ],
            )?;
            u.set(u.get(this, "dragItemSlot3")?, "dragEnabled", Flag(false))?;
            u.set(u.get(this, "dragItemSlot3")?, "visible", Flag(false))?;
            u.set(
                u.get(this, "_price")?,
                "cost",
                u.get(
                    u.class("survarium.messages.MessageCraftItem")?,
                    "_regularCost",
                )?,
            )?;
        }
        u.send(this, "updateCraftChance", &[])?;
        u.send(this, "checkAcceptButton", &[])?;
        Ok(Undefined)
    }

    fn remove_chance_panel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let slots_bottom = Number(u.number(u.plus(
            u.path(this, &["dragItemSlot1", "y"])?,
            u.path(this, &["dragItemSlot1", "height"])?,
        )));
        let up = Number(
            ((u.number(u.plus(
                u.path(this, &["checkBoxRegularCost", "y"])?,
                u.path(this, &["checkBoxRegularCost", "textFieldValue", "y"])?,
            ))) - (u.number(slots_bottom)))
                - (14.0),
        );
        u.set(u.get(this, "rerollContainer")?, "visible", Flag(false))?;
        u.set(u.get(this, "decriptionLabel")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "labelSuccessChance")?,
            "visible",
            u.set(u.get(this, "successChanceRegular")?, "visible", Flag(false))?,
        )?;
        u.set(
            u.get(this, "labelFailChance")?,
            "visible",
            u.set(u.get(this, "failChanceRegular")?, "visible", Flag(false))?,
        )?;
        u.set(u.get(this, "labelRegularMoney")?, "visible", Flag(false))?;
        {
            let target_obj = u.get(this, "checkBoxRegularCost")?;
            u.set(
                target_obj,
                "y",
                Number((u.number(u.get(target_obj, "y")?)) - (u.number(up))),
            )?
        };
        Ok(Undefined)
    }

    fn update_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let button_area_height = Number(f64::from(u.int(Number(48.0))));
        let background_bottom = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["background", "height"])?)) - (3.0),
        ))));
        u.set(
            u.get(this, "lockBackground")?,
            "height",
            u.path(this, &["background", "height"])?,
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "y",
            Number(
                (u.number(u.plus(background_bottom, Number(4.0)))) - (u.number(button_area_height)),
            ),
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "y",
            u.path(this, &["btnAccept", "y"])?,
        )?;
        Ok(Undefined)
    }

    fn on_paper_doll_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let dropped_item: Value;
        if u.truth(u.path(event, &["target", "data"])?) {
            dropped_item = u.path(event, &["target", "data"])?;
            if (u.truth(u.get(dropped_item, "equipped")?))
                && (u.equals(u.get(this, "_matchState")?, Number(1.0)))
            {
                u.send(
                    u.class("survarium.controls.Message")?,
                    "showMessage",
                    &[
                        u.text("ok"),
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("craft_message_equipped_item")],
                        )?,
                    ],
                )?;
                u.set(u.get(event, "target")?, "data", Null)?;
            } else if u.compare(
                u.get(dropped_item, "rank")?,
                Number(3.0),
                Comparison::GreaterEqual,
            ) {
                u.send(
                    u.class("survarium.controls.Message")?,
                    "showMessage",
                    &[
                        u.text("ok"),
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("craft_message_modifers_count")],
                        )?,
                    ],
                )?;
                u.set(u.get(event, "target")?, "data", Null)?;
            }
        }
        if (u.truth(u.path(this, &["dragItemSlot2", "data"])?))
            && (u.truth(u.path(this, &["dragItemSlot1", "data"])?))
        {
            if u.equals(
                u.path(this, &["dragItemSlot2", "data", "itemId"])?,
                u.path(this, &["dragItemSlot1", "data", "itemId"])?,
            ) {
                if u.equals(u.get(event, "target")?, u.get(this, "dragItemSlot1")?) {
                    u.set(u.get(this, "dragItemSlot2")?, "data", Null)?;
                } else {
                    u.set(u.get(this, "dragItemSlot1")?, "data", Null)?;
                }
            } else if !(u.truth(u.send(
                u.class("survarium.item.ItemFactory")?,
                "isCraftDonor",
                &[
                    u.path(this, &["dragItemSlot2", "data", "dictId"])?,
                    u.path(this, &["dragItemSlot1", "data", "dictId"])?,
                ],
            )?)) {
                u.send(
                    u.class("survarium.controls.Message")?,
                    "showMessage",
                    &[
                        u.text("ok"),
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("cannot_craft_item")],
                        )?,
                    ],
                )?;
                u.set(u.get(this, "dragItemSlot2")?, "data", Null)?;
            }
        }
        u.send(this, "hideSlotted", &[])?;
        u.send(this, "updateCraftChance", &[])?;
        u.send(this, "checkAcceptButton", &[])?;
        Ok(Undefined)
    }

    fn update_craft_chance(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let main_rank: Value;
        let donor_rank: Value;
        let cost_level: Value;
        let main_item = u.path(this, &["dragItemSlot1", "data"])?;
        let donor_item = u.path(this, &["dragItemSlot2", "data"])?;
        u.set(this, "_craftAvailable", Flag(true))?;
        if (!(u.truth(main_item))) || (!(u.truth(donor_item))) {
            u.set(this, "_craftAvailable", Flag(false))?;
        } else {
            main_rank = Number(f64::from(u.int(u.get(main_item, "rank")?) as u32));
            donor_rank = Number(f64::from(u.int(u.get(donor_item, "rank")?) as u32));
            if u.compare(main_rank, donor_rank, Comparison::Less) {
                u.set(this, "_craftAvailable", Flag(false))?;
                u.send(this, "onWrongModifiers", &[])?;
            }
        }
        if (u.truth(main_item)) || (u.truth(donor_item)) {
            cost_level = Number(f64::from(u.int(if u.truth(main_item) {
                u.get(main_item, "itemLevel")?
            } else {
                if u.truth(donor_item) {
                    u.get(donor_item, "itemLevel")?
                } else {
                    Number(0.0)
                }
            }) as u32));
            u.set(
                u.class("survarium.messages.MessageCraftItem")?,
                "_regularCost",
                u.at(
                    u.get(
                        u.class("survarium.messages.MessageCraftItem")?,
                        "_regularCostArray",
                    )?,
                    cost_level,
                )?,
            )?;
        } else {
            u.set(
                u.class("survarium.messages.MessageCraftItem")?,
                "_regularCost",
                Number(0.0),
            )?;
        }
        if u.truth(u.get(this, "_price")?) {
            u.set(
                u.get(this, "_price")?,
                "cost",
                u.get(
                    u.class("survarium.messages.MessageCraftItem")?,
                    "_regularCost",
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn on_drag(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (event.missing()) || (u.get(event, "dragData")?.missing()) {
            return Ok(Undefined);
        }
        if u.equals(u.get(event, "type")?, u.text("dragStart")) {
            u.set(u.get(this, "dragItemSlot2")?, "highlighted", Flag(true))?;
            u.set(u.get(this, "dragItemSlot1")?, "highlighted", Flag(true))?;
        } else {
            u.set(u.get(this, "dragItemSlot2")?, "highlighted", Flag(false))?;
            u.set(u.get(this, "dragItemSlot1")?, "highlighted", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn check_accept_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let main_item: Value;
        let donor_item: Value;
        let mut can_craft = Flag(true);
        if (u.truth(u.path(this, &["dragItemSlot1", "data"])?))
            && (u.truth(u.path(this, &["dragItemSlot2", "data"])?))
        {
            main_item = u.path(this, &["dragItemSlot1", "data"])?;
            donor_item = u.path(this, &["dragItemSlot2", "data"])?;

            if (u.equals(u.get(main_item, "rank")?, Number(3.0)))
                || (u.equals(u.get(donor_item, "rank")?, Number(3.0)))
                || (u.compare(
                    u.get(u.class("survarium.controls.PlayerInfo")?, "genericMoney")?,
                    u.get(
                        u.class("survarium.messages.MessageCraftItem")?,
                        "_regularCost",
                    )?,
                    Comparison::Less,
                ))
            {
                can_craft = Flag(false);
            }
        }
        u.set(u.get(this, "btnAccept")?, "enabled", {
            let test = u.get(this, "_craftAvailable")?;
            if !u.truth(test) { test } else { can_craft }
        })?;
        Ok(Undefined)
    }

    fn accepts_result(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = u.get(this, "parent")?;
                    if !u.truth(test) {
                        test
                    } else {
                        u.path(this, &["dragItemSlot1", "data"])?
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    {
                        let test = Flag(!(u.truth(id)));
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(id, u.path(this, &["dragItemSlot1", "data", "itemId"])?))
                        }
                    }
                }
            };
            if !u.truth(test) {
                test
            } else {
                {
                    let test = u.path(this, &["dragItemSlot3", "visible"])?;
                    if u.truth(test) {
                        test
                    } else {
                        u.path(this, &["wheels", "visible"])?
                    }
                }
            }
        })))
    }

    fn fill_crafted_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let crafted_item = Value::arg(args, 0);
        let result = Number(f64::from(u.int(Value::arg(args, 1))));
        let new_modifier = Value::arg(args, 2);

        let already_shown = Flag(u.truth(u.path(this, &["dragItemSlot3", "visible"])?));
        u.set(u.get(this, "dragItemSlot3")?, "data", crafted_item)?;
        u.set(u.get(this, "dragItemSlot3")?, "visible", Flag(true))?;
        u.set(
            u.get(this, "dragItemSlot1")?,
            "visible",
            u.set(u.get(this, "dragItemSlot2")?, "visible", Flag(false))?,
        )?;
        u.set(
            u.get(this, "labelNewModifier")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("new_modifier")],
            )?,
        )?;
        u.set(
            u.get(this, "labelNewModifier")?,
            "textColor",
            Number(8356742.0),
        )?;
        u.set(u.get(this, "newModiferRenderer")?, "data", new_modifier)?;
        u.set(
            u.get(this, "newModiferRenderer")?,
            "visible",
            Flag(!new_modifier.missing()),
        )?;
        u.set(u.get(this, "labelNewModifier")?, "visible", Flag(true))?;
        u.set(u.get(this, "_price")?, "visible", Flag(false))?;
        u.set(u.get(this, "btnCancel")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "btnAccept")?,
            "x",
            Number(
                ((u.number(u.get(this, "width")?))
                    - (u.number(u.path(this, &["btnAccept", "width"])?)))
                    / (2.0),
            ),
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_craft_accept")],
            )?,
        )?;
        let up = Number(u.number(if u.truth(already_shown) {
            Number((341.0) - (u.number(u.path(this, &["background", "height"])?)))
        } else {
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    Number(
                        (u.number(u.send(
                            u.class("Math")?,
                            "min",
                            &[
                                u.path(this, &["labelNewModifier", "y"])?,
                                u.path(this, &["newModiferRenderer", "y"])?,
                            ],
                        )?)) - (u.number(u.path(this, &["rerollContainer", "y"])?)),
                    ),
                ],
            )?
        }));
        if !(u.truth(already_shown)) {
            {
                let target_obj = u.get(this, "labelNewModifier")?;
                u.set(
                    target_obj,
                    "y",
                    Number((u.number(u.get(target_obj, "y")?)) - (u.number(up))),
                )?
            };
            {
                let target_obj = u.get(this, "newModiferRenderer")?;
                u.set(
                    target_obj,
                    "y",
                    Number((u.number(u.get(target_obj, "y")?)) - (u.number(up))),
                )?
            };
        }
        u.set(
            u.get(this, "background")?,
            "height",
            Number((341.0) - (u.number(up))),
        )?;
        u.send(this, "updateLayout", &[])?;
        u.send(this, "lockWindow", &[Flag(false)])?;
        if u.equals(result, Number(-2.0)) {
            u.send(
                u.class("survarium.controls.Message")?,
                "showMessage",
                &[
                    u.text("ok"),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("cannot_craft_item")],
                    )?,
                ],
            )?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("closeCraft")])?],
            )?;
        } else {
            u.send(this, "offerContinue", &[])?;
        }
        Ok(Undefined)
    }

    fn drop_item(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "dragItemSlot2")?, "data", Null)?;
        u.send(
            u.get(this, "dragItemSlot2")?,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("dropedIn")])?],
        )?;
        Ok(Undefined)
    }

    fn swap_items(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let main_item = u.path(this, &["dragItemSlot1", "data"])?;
        u.set(
            u.get(this, "dragItemSlot1")?,
            "data",
            u.path(this, &["dragItemSlot2", "data"])?,
        )?;
        u.set(u.get(this, "dragItemSlot2")?, "data", main_item)?;
        u.send(
            u.get(this, "dragItemSlot2")?,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("dropedIn")])?],
        )?;
        Ok(Undefined)
    }

    fn on_wrong_modifiers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let message_data = u.record(&[
            (
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("craft_message_modifiers_difference")],
                )?,
            ),
            ("onYes", u.get(this, "swapItems")?),
            ("onNo", u.get(this, "dropItem")?),
            (
                "label_ok",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("ok")],
                )?,
            ),
            (
                "label_cancel",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("cancel")],
                )?,
            ),
        ]);
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[u.text("apply"), message_data, Flag(true)],
        )?;
        Ok(Undefined)
    }

    fn lock_window(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let locked = Flag(u.truth(Value::arg(args, 0)));
        u.send(u.get(this, "wheels")?, "playAnimation", &[locked])?;
        u.set(u.get(this, "wheels")?, "visible", locked)?;
        u.set(u.get(this, "lockBackground")?, "visible", locked)?;
        u.set(this, "mouseEnabled", Flag(!(u.truth(locked))))?;
        u.set(this, "mouseChildren", Flag(!(u.truth(locked))))?;
        if u.truth(locked) {
            u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        } else {
            u.send(this, "checkAcceptButton", &[])?;
        }
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let main: Value;
        let offers: Value;
        let result: Value;
        let mod_: Value;
        let factory: Value;
        let display: Value;
        if !(u.truth(u.path(this, &["btnAccept", "enabled"])?)) {
            return Ok(Undefined);
        }
        if ((u.truth(u.path(this, &["dragItemSlot1", "data"])?))
            && (u.truth(u.path(this, &["dragItemSlot2", "data"])?)))
            && (!(u.truth(u.path(this, &["dragItemSlot3", "visible"])?)))
        {
            main = u.cast(
                u.path(this, &["dragItemSlot1", "data"])?,
                u.class("survarium.data.ItemData")?,
            );
            offers = u.send(u.class("survarium.item.RerollPreview")?, "upgrade", &[main])?;
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "itemCall",
                &[
                    u.text("craft_item"),
                    u.path(this, &["dragItemSlot1", "data", "itemId"])?,
                    u.path(this, &["dragItemSlot2", "data", "itemId"])?,
                    Number(0.0),
                    Number(f64::from(u.int(if u.truth(offers) {
                        Number(1.0)
                    } else {
                        Number(0.0)
                    }) as u32)),
                ],
            )?;
            if u.truth(offers) {
                result = u.send(main, "clone", &[])?;
                mod_ = u.at(offers, Number(0.0))?;
                factory = u.construct(u.class("survarium.item.ItemFactory")?, &[])?;
                u.send(factory, "fillModifierDescription", &[mod_])?;
                u.set(
                    result,
                    "modifiers",
                    if u.truth(u.get(main, "modifiers")?) {
                        u.send(u.get(main, "modifiers")?, "concat", &[u.list(&[mod_])])?
                    } else {
                        u.list(&[mod_])
                    },
                )?;
                u.set(result, "rank", u.plus(u.get(main, "rank")?, Number(1.0)))?;
                display = u.record(&[
                    (
                        "icon",
                        u.send(
                            u.send(
                                u.class("survarium.data.IconContainer")?,
                                "getInstance",
                                &[u.text("modifiers")],
                            )?,
                            "getIcon",
                            &[u.get(mod_, "icon")?],
                        )?,
                    ),
                    ("label", u.get(mod_, "textValue")?),
                ]);
                u.send(
                    u.class("survarium.item.ModificationRolls")?,
                    "withRange",
                    &[display, mod_],
                )?;
                u.send(
                    u.class("survarium.item.RerollPreview")?,
                    "sent",
                    &[
                        u.get(main, "itemId")?,
                        u.get(
                            u.class("survarium.messages.MessageCraftItem")?,
                            "_regularCost",
                        )?,
                        u.path(this, &["dragItemSlot2", "data", "itemId"])?,
                        mod_,
                    ],
                )?;
                u.send(this, "fillCraftedItem", &[result, Number(1.0), display])?;
            } else {
                u.send(this, "lockWindow", &[Flag(true)])?;
            }
            return Ok(Undefined);
        }
        Ok(Undefined)
    }

    fn offer_continue(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "btnCancel")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_exit_label")],
            )?,
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("btn_go_to_online_store")],
            )?,
        )?;
        u.set(u.get(this, "btnCancel")?, "visible", Flag(true))?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(true))?;
        let middle = Number((u.number(u.get(this, "width")?)) / (2.0));
        u.set(
            u.get(this, "btnAccept")?,
            "x",
            Number(
                ((u.number(middle)) - (u.number(u.path(this, &["btnAccept", "width"])?))) - (4.0),
            ),
        )?;
        u.set(u.get(this, "btnCancel")?, "x", u.plus(middle, Number(4.0)))?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onContinue")?],
        )?;
        Ok(Undefined)
    }

    fn on_continue(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let main = u.path(this, &["dragItemSlot1", "data"])?;
        let list = if !u.get(this, "parent")?.missing() {
            u.cast(
                u.at(u.get(this, "parent")?, u.text("inventory_list"))?,
                u.class("survarium.controls.InventoryList")?,
            )
        } else {
            Null
        };
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("closeCraft")])?],
        )?;
        if (main.missing()) || (list.missing()) {
            return Ok(Undefined);
        }
        let item = u.send(list, "getInventoryItem", &[u.get(main, "itemId")?])?;
        if (((item.missing()) || (!(u.truth(u.get(item, "enabled")?))))
            || (u.compare(u.get(item, "rank")?, Number(3.0), Comparison::GreaterEqual)))
            || (!(u.truth(u.send(
                u.class("survarium.item.ItemFactory")?,
                "isItemCraftable",
                &[item],
            )?)))
        {
            return Ok(Undefined);
        }
        u.send(list, "setPrimaryItem", &[item])?;
        u.send(
            list,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("craft_item")])?],
        )?;
        Ok(Undefined)
    }

    fn compare_with(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let main = u.path(this, &["dragItemSlot1", "data"])?;
        if ((main.missing()) || (item.missing()))
            || (u.equals(u.get(item, "itemId")?, u.get(main, "itemId")?))
        {
            return Ok(Null);
        }
        let result = if u.truth(u.path(this, &["dragItemSlot3", "visible"])?) {
            u.cast(
                u.path(this, &["dragItemSlot3", "data"])?,
                u.class("survarium.data.ItemData")?,
            )
        } else {
            Null
        };
        if result.missing() {
            return Ok(main);
        }
        let upgraded = u.send(result, "clone", &[])?;
        u.set(upgraded, "descriptor", u.get(main, "descriptor")?)?;
        u.set(upgraded, "itemId", u.get(main, "itemId")?)?;
        u.set(upgraded, "upgrades", u.get(main, "upgrades")?)?;
        Ok(upgraded)
    }

    fn on_possible_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let slot = u.cast(u.get(e, "currentTarget")?, u.class("MovieClip")?);
        if (slot.missing()) || (u.get(slot, "data")?.missing()) {
            u.send(u.get(this, "_possible")?, "hide", &[])?;
            return Ok(Undefined);
        }
        let added = if (u.equals(slot, u.get(this, "dragItemSlot3")?))
            && (u.truth(u.path(this, &["newModiferRenderer", "visible"])?))
        {
            u.path(this, &["newModiferRenderer", "data"])?
        } else {
            Null
        };
        u.set(u.get(this, "_possible")?, "item", u.get(slot, "data")?)?;
        u.send(
            u.get(this, "_possible")?,
            "select",
            &[
                if ((u.truth(added)) && (u.truth(u.get(added, "props")?)))
                    && (u.truth(u.path(added, &["props", "length"])?))
                {
                    u.get(u.at(u.get(added, "props")?, Number(0.0))?, "prop_id")?
                } else {
                    Undefined
                },
            ],
        )?;
        u.send(
            u.get(this, "_possible")?,
            "show",
            &[
                u.get(this, "background")?,
                u.get(
                    u.send(
                        slot,
                        "getBounds",
                        &[u.path(this, &["background", "parent"])?],
                    )?,
                    "top",
                )?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_possible_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "_possible")?, "hide", &[])?;
        Ok(Undefined)
    }

    fn hide_slotted(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let list = if !u.get(this, "parent")?.missing() {
            u.cast(
                u.at(u.get(this, "parent")?, u.text("inventory_list"))?,
                u.class("survarium.controls.InventoryList")?,
            )
        } else {
            Null
        };
        if list.missing() {
            return Ok(Undefined);
        }
        let ids = u.list(&[]);
        if u.truth(u.path(this, &["dragItemSlot1", "data"])?) {
            u.send(
                ids,
                "push",
                &[u.path(this, &["dragItemSlot1", "data", "itemId"])?],
            )?;
        }
        if u.truth(u.path(this, &["dragItemSlot2", "data"])?) {
            u.send(
                ids,
                "push",
                &[u.path(this, &["dragItemSlot2", "data", "itemId"])?],
            )?;
        }
        u.send(list, "hideCraftSlotted", &[ids])?;
        Ok(Undefined)
    }

    fn on_slot_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let slot = u.cast(u.get(e, "currentTarget")?, u.class("MovieClip")?);
        if ((slot.missing()) || (u.get(slot, "data")?.missing()))
            || (u.truth(u.path(this, &["dragItemSlot3", "visible"])?))
        {
            return Ok(Undefined);
        }
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ListEvent")?,
                &[
                    u.text("itemRollOver"),
                    Flag(false),
                    Flag(false),
                    Number(-1.0),
                    Number(-1.0),
                    Number(-1.0),
                    u.cast(
                        slot,
                        u.class("scaleform.clik.interfaces.IListItemRenderer")?,
                    ),
                    u.get(slot, "data")?,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn on_slot_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ListEvent")?,
                &[
                    u.text("itemRollOut"),
                    Flag(false),
                    Flag(false),
                    Number(-1.0),
                    Number(-1.0),
                    Number(-1.0),
                    u.cast(
                        u.get(e, "currentTarget")?,
                        u.class("scaleform.clik.interfaces.IListItemRenderer")?,
                    ),
                    Null,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn on_slot_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.set(
            this,
            "_slotDownX",
            u.get(
                u.cast(u.get(e, "currentTarget")?, u.class("MovieClip")?),
                "mouseX",
            )?,
        )?;
        u.set(
            this,
            "_slotDownY",
            u.get(
                u.cast(u.get(e, "currentTarget")?, u.class("MovieClip")?),
                "mouseY",
            )?,
        )?;
        Ok(Undefined)
    }

    fn on_slot_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let slot = u.cast(u.get(e, "currentTarget")?, u.class("MovieClip")?);
        let list = if !u.get(this, "parent")?.missing() {
            u.cast(
                u.at(u.get(this, "parent")?, u.text("inventory_list"))?,
                u.class("survarium.controls.InventoryList")?,
            )
        } else {
            Null
        };
        if (((slot.missing()) || (u.get(slot, "data")?.missing())) || (list.missing()))
            || (u.truth(u.path(this, &["dragItemSlot3", "visible"])?))
        {
            return Ok(Undefined);
        }
        if (u.compare(
            u.send(
                u.class("Math")?,
                "abs",
                &[Number(
                    (u.number(u.get(slot, "mouseX")?)) - (u.number(u.get(this, "_slotDownX")?)),
                )],
            )?,
            Number(3.0),
            Comparison::Greater,
        )) || (u.compare(
            u.send(
                u.class("Math")?,
                "abs",
                &[Number(
                    (u.number(u.get(slot, "mouseY")?)) - (u.number(u.get(this, "_slotDownY")?)),
                )],
            )?,
            Number(3.0),
            Comparison::Greater,
        )) {
            return Ok(Undefined);
        }
        u.send(list, "showCraftSlotMenu", &[u.get(slot, "data")?, this])?;
        Ok(Undefined)
    }

    fn slot_compare_with(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        Ok(if u.equals(slot, u.get(this, "dragItemSlot1")?) {
            u.path(this, &["dragItemSlot2", "data"])?
        } else {
            if u.equals(slot, u.get(this, "dragItemSlot2")?) {
                u.path(this, &["dragItemSlot1", "data"])?
            } else {
                Null
            }
        })
    }

    fn holds(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let main = u.path(this, &["dragItemSlot1", "data"])?;
        let donor = u.path(this, &["dragItemSlot2", "data"])?;
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(!main.missing());
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.get(main, "itemId")?, item_id))
                }
            };
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(!donor.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(donor, "itemId")?, item_id))
                    }
                }
            }
        })))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_regularCostArray", u.list(&[]))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_slotDownX", Number(0.0))?;
        u.set(this, "_slotDownY", Number(0.0))?;
        u.base_init(this, "survarium.messages.MessageAccept", &[])?;
        let renderer_class = u.cast(
            u.builtin(Builtin::Definition, &[u.text("SrvBasePDRenderer")])?,
            u.class("Class")?,
        );
        if !(u.truth(renderer_class)) {
            return Ok(Undefined);
        }
        u.set(this, "dragItemSlot1", u.construct(renderer_class, &[])?)?;
        u.set(this, "dragItemSlot2", u.construct(renderer_class, &[])?)?;
        u.set(this, "dragItemSlot3", u.construct(renderer_class, &[])?)?;
        let slot_offset_x = Number(f64::from(u.int(Number(25.0))));
        u.set(
            u.get(this, "dragItemSlot1")?,
            "x",
            u.plus(Number(24.0), slot_offset_x),
        )?;
        u.set(u.get(this, "dragItemSlot1")?, "y", Number(44.0))?;
        u.set(
            u.get(this, "dragItemSlot2")?,
            "x",
            u.plus(Number(208.0), slot_offset_x),
        )?;
        u.set(u.get(this, "dragItemSlot2")?, "y", Number(44.0))?;
        u.set(
            u.get(this, "dragItemSlot3")?,
            "x",
            u.plus(Number(112.0), slot_offset_x),
        )?;
        u.set(u.get(this, "dragItemSlot3")?, "y", Number(44.0))?;
        u.send(
            this,
            "addChildAt",
            &[
                u.get(this, "dragItemSlot1")?,
                Number((u.number(u.get(this, "numChildren")?)) - (3.0)),
            ],
        )?;
        u.send(
            this,
            "addChildAt",
            &[
                u.get(this, "dragItemSlot2")?,
                Number((u.number(u.get(this, "numChildren")?)) - (3.0)),
            ],
        )?;
        u.send(
            this,
            "addChildAt",
            &[
                u.get(this, "dragItemSlot3")?,
                Number((u.number(u.get(this, "numChildren")?)) - (3.0)),
            ],
        )?;
        u.set(
            u.path(this, &["dragItemSlot1", "itemRenderer"])?,
            "showLoadouts",
            Flag(true),
        )?;
        u.set(
            u.path(this, &["dragItemSlot2", "itemRenderer"])?,
            "showLoadouts",
            Flag(true),
        )?;
        Ok(Undefined)
    }
}

pub mod message_create_char {
    use super::*;
    pub const MESSAGE_CREATE_CHAR: Panel = Panel {
        name: "survarium.messages.MessageCreateChar",
        base: "survarium.messages.MessageApply",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldMoney", Kind::Reference),
            Field("textFieldAction", Kind::Reference),
            Field("textInput", Kind::Reference),
            Field("coinIcon", Kind::Reference),
            Method("onChange", on_change),
            Method("configUI", config_ui),
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: Some(build),
    };

    fn on_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "btnAccept")?,
            "enabled",
            Flag(u.compare(
                u.path(this, &["textInput", "textField", "length"])?,
                Number(0.0),
                Comparison::Greater,
            )),
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let total_row_width: Value;
        u.base_send(this, "survarium.messages.MessageApply", "configUI", &[])?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "textFieldMoney")?,
                "text",
                u.send(u.path(this, &["_data", "createCost"])?, "toString", &[])?,
            )?;
            u.send(
                u.get(this, "coinIcon")?,
                "gotoAndStop",
                &[u.plus(u.path(this, &["_data", "createCostType"])?, Number(1.0))],
            )?;
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "text"])?,
            )?;
            u.set(
                u.get(this, "textFieldAction")?,
                "text",
                u.path(this, &["_data", "stext"])?,
            )?;
            u.set(
                u.get(this, "textInput")?,
                "defaultText",
                u.path(this, &["_data", "dtext"])?,
            )?;
            total_row_width = Number(f64::from(u.int(u.add(&[
                u.path(this, &["textFieldAction", "textWidth"])?,
                u.path(this, &["coinIcon", "width"])?,
                u.path(this, &["textFieldMoney", "textWidth"])?,
                Number(15.0),
            ])) as u32));
            u.set(
                u.get(this, "textFieldAction")?,
                "x",
                Number(
                    ((u.number(u.path(this, &["background", "width"])?))
                        - (u.number(total_row_width)))
                        / (2.0),
                ),
            )?;
            u.set(
                u.get(this, "coinIcon")?,
                "x",
                u.add(&[
                    u.path(this, &["textFieldAction", "x"])?,
                    u.path(this, &["textFieldAction", "textWidth"])?,
                    Number(13.0),
                ]),
            )?;
            u.set(
                u.get(this, "textFieldMoney")?,
                "x",
                u.add(&[
                    u.path(this, &["coinIcon", "x"])?,
                    u.path(this, &["coinIcon", "width"])?,
                    Number(2.0),
                ]),
            )?;
        }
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
        u.base_send(
            this,
            "survarium.messages.MessageApply",
            "onMessageCancel",
            &[],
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
        if u.truth(u.get(this, "_data")?) {
            if u.is(u.path(this, &["_data", "onYes"])?, u.class("Function")?) {
                u.send(
                    u.get(this, "_data")?,
                    "onYes",
                    &[u.path(this, &["textInput", "textField"])?],
                )?;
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
        u.base_send(
            this,
            "survarium.messages.MessageApply",
            "onMessageAccept",
            &[],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("accept_changes"),
                u.path(this, &["_data", "selectedIndex"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "textFieldMoney",
            u.construct(u.class("TextField")?, &[])?,
        )?;
        u.set(
            this,
            "textFieldAction",
            u.construct(u.class("TextField")?, &[])?,
        )?;
        u.set(
            this,
            "textInput",
            u.construct(u.class("scaleform.clik.controls.TextInput")?, &[])?,
        )?;
        u.set(this, "coinIcon", u.construct(u.class("CoinsIcon2")?, &[])?)?;
        u.base_init(this, "survarium.messages.MessageApply", &[])?;
        u.set(u.get(this, "background")?, "width", Number(307.0))?;
        u.set(u.get(this, "background")?, "height", Number(180.0))?;
        u.send(this, "addChild", &[u.get(this, "background")?])?;
        let filters = u.list(&[u.construct(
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
        let fr_label = u.construct(
            u.class("TextFormat")?,
            &[u.text("Calibri"), Number(16.0), Number(16777215.0)],
        )?;
        u.set(
            u.path(this, &["textInput", "textField"])?,
            "filters",
            filters,
        )?;
        u.set(u.get(this, "textFieldAction")?, "x", Number(22.0))?;
        u.set(u.get(this, "textFieldAction")?, "y", Number(90.0))?;
        u.set(u.get(this, "textFieldAction")?, "width", Number(300.0))?;
        u.set(u.get(this, "textFieldAction")?, "height", Number(30.0))?;
        u.set(u.get(this, "textFieldAction")?, "selectable", Flag(false))?;
        u.set(
            u.get(this, "textFieldAction")?,
            "defaultTextFormat",
            fr_label,
        )?;
        u.set(u.get(this, "textFieldAction")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "textFieldAction")?, "filters", filters)?;
        u.set(u.get(this, "textFieldMoney")?, "x", Number(245.0))?;
        u.set(
            u.get(this, "textFieldMoney")?,
            "y",
            u.path(this, &["textFieldAction", "y"])?,
        )?;
        u.set(u.get(this, "textFieldMoney")?, "width", Number(100.0))?;
        u.set(
            u.get(this, "textFieldMoney")?,
            "defaultTextFormat",
            fr_label,
        )?;
        u.set(u.get(this, "textFieldMoney")?, "selectable", Flag(false))?;
        u.set(u.get(this, "textFieldMoney")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "textFieldMoney")?, "filters", filters)?;
        u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?;
        u.send(u.get(this, "coinIcon")?, "gotoAndStop", &[Number(2.0)])?;
        u.send(this, "addChild", &[u.get(this, "coinIcon")?])?;
        u.set(u.get(this, "textInput")?, "defaultText", u.text(""))?;
        u.set(u.get(this, "textInput")?, "maxChars", Number(31.0))?;
        u.send(
            u.path(this, &["textInput", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "onChange")?,
            ],
        )?;
        u.set(u.get(this, "textInput")?, "x", Number(40.0))?;
        u.set(u.get(this, "textInput")?, "y", Number(50.0))?;
        u.send(
            u.get(this, "textInput")?,
            "setSize",
            &[Number(230.0), u.path(this, &["textInput", "height"])?],
        )?;
        u.set(u.get(this, "textFieldMoney")?, "x", Number(245.0))?;
        u.set(
            u.get(this, "coinIcon")?,
            "x",
            Number((u.number(u.path(this, &["textFieldMoney", "x"])?)) - (35.0)),
        )?;
        u.set(
            u.get(this, "coinIcon")?,
            "y",
            u.path(this, &["textFieldMoney", "y"])?,
        )?;
        u.set(u.get(this, "btnAccept")?, "x", Number(28.0))?;
        u.set(
            u.get(this, "btnAccept")?,
            "y",
            Number((u.number(u.path(this, &["background", "height"])?)) - (40.0)),
        )?;
        u.send(this, "addChild", &[u.get(this, "btnAccept")?])?;
        u.set(u.get(this, "btnCancel")?, "x", Number(196.0))?;
        u.set(
            u.get(this, "btnCancel")?,
            "y",
            Number((u.number(u.path(this, &["background", "height"])?)) - (40.0)),
        )?;
        u.send(this, "addChild", &[u.get(this, "btnCancel")?])?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        u.send(this, "addChild", &[u.get(this, "textField")?])?;
        u.send(this, "addChild", &[u.get(this, "textFieldMoney")?])?;
        u.send(this, "addChild", &[u.get(this, "textFieldAction")?])?;
        u.send(this, "addChild", &[u.get(this, "textInput")?])?;
        Ok(Undefined)
    }
}

pub mod message_daily_reward {
    use super::*;
    pub const MESSAGE_DAILY_REWARD: Panel = Panel {
        name: "survarium.messages.MessageDailyReward",
        base: "survarium.messages.MessageInfoBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnClose", Kind::Reference),
            Field("rewardContainer", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldDescr", Kind::Reference),
            Field("rewardsList", Kind::Reference),
            Field("MESSAGE_WIDTH", Kind::Uint),
            Field("_cut", Kind::Number),
            Read("width", get_width),
            Write("width", set_width),
            Method("configUI", config_ui),
            Method("closeUpRight", close_up_right),
        ],
        start: None,
        create: Some(build),
    };

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.get(this, "MESSAGE_WIDTH")?)) - (u.number(u.get(this, "_cut")?)),
        ))
    }

    fn set_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "survarium.messages.MessageInfoBase", "width", value)?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageInfoBase", "configUI", &[])?;
        u.send(
            u.get(this, "btnClose")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageAccept")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        {
            let target_obj = u.get(this, "rewardsList")?;
            u.set(
                target_obj,
                "y",
                Number((u.number(u.get(target_obj, "y")?)) - (1.0)),
            )?
        };
        u.set(u.get(this, "rewardsList")?, "focusable", Flag(false))?;
        u.set(u.get(this, "rewardsList")?, "spacing", Number(0.0))?;
        u.set(u.get(this, "rewardContainer")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "rewardsList")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.cast(u.path(this, &["_data", "data"])?, u.class("Array")?)],
            )?,
        )?;
        u.set(
            u.get(this, "rewardsList")?,
            "selectedIndex",
            Number((u.number(u.path(this, &["_data", "current_day"])?)) - (1.0)),
        )?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "styleSheet",
            u.get(u.class("MainScene")?, "textStyleSheet")?,
        )?;
        u.set(
            u.get(this, "textFieldDescr")?,
            "styleSheet",
            u.get(u.class("MainScene")?, "textStyleSheet")?,
        )?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "text",
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("daily_bonus_label")],
                )?,
                u.text(", "),
                u.send(
                    u.class("survarium.Util")?,
                    "styledChar",
                    &[
                        u.send(
                            u.class("survarium.Util")?,
                            "escapeHtml",
                            &[u.get(u.class("survarium.controls.PlayerInfo")?, "nickname")?],
                        )?,
                        u.text("beige_bright"),
                    ],
                )?,
                u.text("!"),
            ]),
        )?;
        u.set(
            u.get(this, "textFieldDescr")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("daily_bonus_description")],
            )?,
        )?;
        u.send(this, "closeUpRight", &[])?;
        Ok(Undefined)
    }

    fn close_up_right(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut child: Value;

        let mut text: Value;
        let mut box0: Value;

        let mut box_: Value;
        u.send(u.get(this, "rewardsList")?, "validateNow", &[])?;
        let days = u.send(u.get(this, "rewardsList")?, "getBounds", &[this])?;
        let mut frame = u.construct(u.class("Rectangle")?, &[])?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(this, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            child = u.send(this, "getChildAt", &[i])?;
            if (u.truth(u.get(child, "visible")?))
                && (!u.equals(child, u.get(this, "rewardContainer")?))
            {
                frame = u.send(frame, "union", &[u.send(child, "getBounds", &[this])?])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let mut content = Number(u.number(u.get(days, "right")?));
        {
            let iteration_values = u.list(&[
                u.get(this, "textFieldLabel")?,
                u.get(this, "textFieldDescr")?,
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                text = u.at(iteration_values, key_of)?;
                box0 = u.send(text, "getBounds", &[this])?;
                content = Number(u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        content,
                        u.add(&[
                            u.get(box0, "left")?,
                            Number(
                                (u.number(
                                    u.plus(u.get(box0, "width")?, u.get(text, "textWidth")?),
                                )) / (2.0),
                            ),
                            Number(4.0),
                        ]),
                    ],
                )?));
            }
        }
        let margin = Number((u.number(u.get(days, "left")?)) - (u.number(u.get(frame, "left")?)));
        let cut = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "floor",
                    &[Number(
                        ((u.number(u.get(frame, "right")?)) - (u.number(content)))
                            - (u.number(margin)),
                    )],
                )?,
            ],
        )?));
        i = Number(0.0);
        while (u.compare(cut, Number(0.0), Comparison::Greater))
            && (u.compare(i, u.get(this, "numChildren")?, Comparison::Less))
        {
            u.iteration()?;
            child = u.send(this, "getChildAt", &[i])?;
            if (u.equals(child, u.get(this, "rewardsList")?))
                || (u.equals(child, u.get(this, "rewardContainer")?))
            {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            box_ = u.send(child, "getBounds", &[this])?;
            if u.compare(
                u.get(box_, "left")?,
                u.get(days, "right")?,
                Comparison::GreaterEqual,
            ) {
                {
                    let target_obj = child;
                    u.set(
                        target_obj,
                        "x",
                        Number((u.number(u.get(target_obj, "x")?)) - (u.number(cut))),
                    )?
                };
            } else if u.compare(
                u.get(box_, "right")?,
                u.get(days, "right")?,
                Comparison::Greater,
            ) {
                {
                    let target_obj = child;
                    u.set(
                        target_obj,
                        "width",
                        Number((u.number(u.get(target_obj, "width")?)) - (u.number(cut))),
                    )?
                };
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(this, "_cut", cut)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MESSAGE_WIDTH", Number(604.0))?;
        u.set(this, "_cut", Number(0.0))?;
        u.base_init(this, "survarium.messages.MessageInfoBase", &[])?;
        Ok(Undefined)
    }
}

pub mod message_enter_name {
    use super::*;
    pub const MESSAGE_ENTER_NAME: Panel = Panel {
        name: "survarium.messages.MessageEnterName",
        base: "survarium.messages.MessageBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnAccept", Kind::Reference),
            Field("btnCancel", Kind::Reference),
            Field("btnClose", Kind::Reference),
            Field("background", Kind::Reference),
            Field("radioButtonPremium", Kind::Reference),
            Field("radioButtonVouchers", Kind::Reference),
            Field("_price", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("nickName", Kind::Reference),
            Field("warning", Kind::Reference),
            Field("warningGlow", Kind::Reference),
            Field("_nickname", Kind::String),
            Field("lastNickName", Kind::String),
            Field("lastCaretIndex", Kind::Int),
            Field("BANNED_CHARS", Kind::String),
            Field("warning_text", Kind::String),
            Field("MIN_CHARS", Kind::Int),
            Field("MAX_CHARS", Kind::Int),
            Field("progressIndicator", Kind::Reference),
            Field("timer", Kind::Reference),
            Field("timerRequest", Kind::Reference),
            Field("_validNickname", Kind::Boolean),
            Read("width", get_width),
            Read("height", get_height),
            Method("handleInput", handle_input),
            Method("close", close),
            Method("configUI", config_ui),
            Method("handleRequestFailed", handle_request_failed),
            Method("requestNameValidation", request_name_validation),
            Method("updateCaretIndex", update_caret_index),
            Method("updateNickname", update_nickname),
            Method(
                "checkLocalNicknameValidation",
                check_local_nickname_validation,
            ),
            Method("handleNicknameValidation", handle_nickname_validation),
            Method("onMessageCancel", on_message_cancel),
            Method("cancelByEsc", cancel_by_esc),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: Some(build),
    };

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["background", "width"])?)))
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["background", "height"])?)))
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                0
            } else if case_value == u.get(u.class("Keyboard")?, "BACK")? {
                1
            } else {
                2
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyUp")) {
                    u.send(this, "onMessageAccept", &[Null])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.equals(u.get(details, "value")?, u.text("keyUp"))
                    && u.is(
                        Flag(!(u.truth(u.path(this, &["stage", "focus"])?))),
                        u.class("TextField")?,
                    )
                {
                    u.send(this, "onMessageCancel", &[Null])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onMessageCancel", &[Null])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("change")],
            )?,
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("cancel")],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("change_name_label")],
            )?,
        )?;
        u.base_send(this, "survarium.messages.MessageBase", "configUI", &[])?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageAccept")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "btnCancel")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageCancel")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "nickName")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "updateNickname")?,
            ],
        )?;
        u.send(
            u.get(this, "nickName")?,
            "addEventListener",
            &[
                u.get(u.class("TextEvent")?, "TEXT_INPUT")?,
                u.get(this, "updateCaretIndex")?,
            ],
        )?;
        u.set(this, "tabEnabled", Flag(true))?;
        u.set(
            u.get(this, "nickName")?,
            "maxChars",
            u.get(this, "MAX_CHARS")?,
        )?;
        u.set(this, "_nickname", u.path(this, &["_data", "nickname"])?)?;
        let bracket_index = Number(f64::from(u.int(u.send(
            u.get(this, "_nickname")?,
            "indexOf",
            &[u.text("]")],
        )?)));
        if !u.equals(bracket_index, Number(-1.0)) {
            u.set(
                this,
                "_nickname",
                u.send(
                    u.get(this, "_nickname")?,
                    "substr",
                    &[
                        u.plus(bracket_index, Number(1.0)),
                        u.path(this, &["_nickname", "length"])?,
                    ],
                )?,
            )?;
        }
        u.set(u.get(this, "nickName")?, "text", u.get(this, "_nickname")?)?;
        u.set(this, "lastNickName", u.get(this, "_nickname")?)?;
        u.set(u.get(this, "warning")?, "visible", Flag(false))?;
        u.set(u.get(this, "radioButtonVouchers")?, "visible", Flag(false))?;
        u.set(
            this,
            "_price",
            u.construct(
                u.class("survarium.controls.SilverPrice")?,
                &[
                    u.get(this, "radioButtonPremium")?,
                    u.plus(
                        u.path(this, &["background", "x"])?,
                        Number((u.number(u.path(this, &["background", "width"])?)) / (2.0)),
                    ),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "_price")?,
            "cost",
            u.path(this, &["_data", "cost"])?,
        )?;
        u.send(
            u.get(this, "_price")?,
            "fitWindow",
            &[
                u.get(this, "background")?,
                u.list(&[u.get(this, "btnAccept")?, u.get(this, "btnCancel")?]),
            ],
        )?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        u.send(
            u.get(this, "timer")?,
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER")?,
                u.get(this, "requestNameValidation")?,
            ],
        )?;
        u.send(
            u.get(this, "timerRequest")?,
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER")?,
                u.get(this, "handleRequestFailed")?,
            ],
        )?;
        u.send(
            u.get(this, "progressIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "progressIndicator")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "timer")?,
            "delay",
            u.path(this, &["_data", "changeNameDelay"])?,
        )?;
        u.set(
            u.get(this, "timerRequest")?,
            "delay",
            u.path(this, &["_data", "changeNameFailedDelay"])?,
        )?;
        if u.truth(u.get(this, "stage")?) {
            u.set(u.get(this, "stage")?, "focus", u.get(this, "nickName")?)?;
            u.send(
                u.get(this, "nickName")?,
                "setSelection",
                &[Number(0.0), u.path(this, &["nickName", "text", "length"])?],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_request_failed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "timerRequest")?, "stop", &[])?;
        u.send(
            u.get(this, "progressIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "progressIndicator")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn request_name_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "timerRequest")?, "reset", &[])?;
        u.send(u.get(this, "timerRequest")?, "start", &[])?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("request_nickname_validation"),
                u.get(this, "lastNickName")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn update_caret_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "lastCaretIndex",
            u.path(this, &["nickName", "caretIndex"])?,
        )?;
        Ok(Undefined)
    }

    fn update_nickname(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let text = u.coerce(u.path(this, &["nickName", "text"])?, Kind::String);

        u.set(this, "lastNickName", text)?;
        u.send(
            u.get(this, "progressIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "progressIndicator")?, "visible", Flag(false))?;
        if !u.equals(u.get(this, "lastNickName")?, u.get(this, "_nickname")?) {
            u.send(u.get(this, "timer")?, "reset", &[])?;
            u.send(u.get(this, "timer")?, "start", &[])?;
            u.send(
                u.get(this, "progressIndicator")?,
                "gotoAndPlay",
                &[Number(1.0)],
            )?;
            u.set(u.get(this, "progressIndicator")?, "visible", Flag(true))?;
            u.set(this, "_validNickname", Flag(false))?;
        }
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        Ok(Undefined)
    }

    fn check_local_nickname_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.compare(
                    u.path(this, &["lastNickName", "length"])?,
                    u.get(this, "MIN_CHARS")?,
                    Comparison::GreaterEqual,
                ));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.path(this, &["lastNickName", "length"])?,
                        u.get(this, "MAX_CHARS")?,
                        Comparison::LessEqual,
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.path(this, &["_data", "cost"])?,
                    u.get(u.class("survarium.controls.PlayerInfo")?, "genericMoney")?,
                    Comparison::LessEqual,
                ))
            }
        })))
    }

    fn handle_nickname_validation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let result = Flag(u.truth(Value::arg(args, 0)));
        let nickname = u.coerce(Value::arg(args, 1), Kind::String);
        let message = u.coerce(args.get(2).copied().unwrap_or(Null), Kind::String);
        if !u.equals(u.get(this, "lastNickName")?, nickname) {
            return Ok(Undefined);
        }
        u.send(u.get(this, "timerRequest")?, "stop", &[])?;
        u.send(
            u.get(this, "progressIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "progressIndicator")?, "visible", Flag(false))?;
        u.set(this, "_validNickname", result)?;
        u.set(u.get(this, "btnAccept")?, "enabled", {
            let test = result;
            if !u.truth(test) {
                test
            } else {
                u.send(this, "checkLocalNicknameValidation", &[])?
            }
        })?;
        if u.equals(result, Flag(false)) {
            u.set(u.get(this, "warning")?, "visible", Flag(true))?;
            u.send(u.get(this, "warning")?, "showWarning", &[message])?;
        }
        Ok(Undefined)
    }

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?, u.text("no")],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[u.text("input"), u.get(this, "handleInput")?],
        )?;
        u.send(u.get(this, "timerRequest")?, "stop", &[])?;
        u.send(u.get(this, "timer")?, "stop", &[])?;
        Ok(Undefined)
    }

    fn cancel_by_esc(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onMessageCancel", &[Null])?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.path(this, &["btnAccept", "enabled"])?)) {
            return Ok(Undefined);
        }
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?, u.text("yes"), u.get(this, "_data")?],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("change_player_nickname"),
                u.path(this, &["nickName", "text"])?,
                Number(0.0),
            ],
        )?;
        u.send(u.get(this, "timerRequest")?, "stop", &[])?;
        u.send(u.get(this, "timer")?, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "lastCaretIndex", Number(-1.0))?;
        u.set(this, "BANNED_CHARS", u.text("[]><|?*/\\:\".'"))?;
        u.set(this, "warning_text", u.text("[ ] > < | ? * /  : \"."))?;
        u.set(this, "MIN_CHARS", Number(3.0))?;
        u.set(this, "MAX_CHARS", Number(20.0))?;
        u.set(
            this,
            "timer",
            u.construct(u.class("Timer")?, &[Number(1000.0), Number(1.0)])?,
        )?;
        u.set(
            this,
            "timerRequest",
            u.construct(u.class("Timer")?, &[Number(6000.0), Number(1.0)])?,
        )?;
        u.base_init(this, "survarium.messages.MessageBase", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(13.0)],
        )?;
        Ok(Undefined)
    }
}

pub mod message_exit {
    use super::*;
    pub const MESSAGE_EXIT: Panel = Panel {
        name: "survarium.messages.MessageExit",
        base: "survarium.messages.MessageAccept",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textField", Kind::Reference),
            Field("background", Kind::Reference),
            Method("configUI", config_ui),
            Method("cleanUp", clean_up),
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
            Method("onRemoved", on_removed),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageAccept", "configUI", &[])?;
        if (u.truth(u.get(this, "_data")?)) && (u.truth(u.get(this, "textField")?)) {
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "text"])?,
            )?;
            u.set(
                u.get(this, "textField")?,
                "y",
                Number(
                    (((u.number(u.path(this, &["background", "height"])?))
                        - (u.number(u.path(this, &["btnAccept", "y"])?)))
                        - (u.number(u.path(this, &["textField", "textHeight"])?)))
                        / (2.0),
                ),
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

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "onRemoved")?,
            ],
        )?;
        if u.truth(u.get(this, "_data")?) {
            if u.is(u.path(this, &["_data", "onNo"])?, u.class("Function")?) {
                u.send(u.get(this, "_data")?, "onNo", &[])?;
            }
            u.set(u.get(this, "_data")?, "onNo", Null)?;
            u.set(u.get(this, "_data")?, "onYes", Null)?;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("cancel_changes"),
                    u.path(this, &["_data", "selectedIndex"])?,
                ],
            )?;
        }
        u.base_send(
            this,
            "survarium.messages.MessageAccept",
            "onMessageCancel",
            &[],
        )?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let fn_: Value;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "onRemoved")?,
            ],
        )?;
        u.base_send(
            this,
            "survarium.messages.MessageAccept",
            "onMessageAccept",
            &[],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("accept_changes"),
                u.path(this, &["_data", "selectedIndex"])?,
            ],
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
        u.send(this, "onMessageCancel", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "textField", u.construct(u.class("TextField")?, &[])?)?;
        u.set(
            this,
            "background",
            u.construct(u.class("MessageSmallBackground")?, &[])?,
        )?;
        u.base_init(this, "survarium.messages.MessageAccept", &[])?;
        u.send(this, "addChild", &[u.get(this, "background")?])?;
        let filters = u.list(&[u.construct(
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
        let fr_label = u.construct(
            u.class("TextFormat")?,
            &[u.text("Calibri"), Number(16.0), Number(16777215.0)],
        )?;
        u.set(u.get(this, "textField")?, "x", Number(18.0))?;
        u.set(u.get(this, "textField")?, "y", Number(17.0))?;
        u.set(u.get(this, "textField")?, "width", Number(275.0))?;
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
        u.set(u.get(this, "btnAccept")?, "x", Number(11.0))?;
        u.set(
            u.get(this, "btnAccept")?,
            "y",
            Number(
                ((u.number(u.path(this, &["background", "height"])?))
                    - (u.number(u.path(this, &["btnAccept", "height"])?)))
                    - (11.0),
            ),
        )?;
        u.send(this, "addChild", &[u.get(this, "btnAccept")?])?;
        u.set(
            u.get(this, "btnCancel")?,
            "x",
            Number(
                ((u.number(u.path(this, &["background", "width"])?))
                    - (u.number(u.path(this, &["btnCancel", "width"])?)))
                    - (11.0),
            ),
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "y",
            u.path(this, &["btnAccept", "y"])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "btnCancel")?])?;
        Ok(Undefined)
    }
}

pub mod message_faction_rank {
    use super::*;
    pub const MESSAGE_FACTION_RANK: Panel = Panel {
        name: "survarium.messages.MessageFactionRank",
        base: "survarium.messages.MessageAccept",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("factionIcon", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldUnlocked", Kind::Reference),
            Field("itemsTileList", Kind::Reference),
            Field("btnPrev", Kind::Reference),
            Field("btnNext", Kind::Reference),
            Method("configUI", config_ui),
            Method("onListIndexChange", on_list_index_change),
            Method("nextItem", next_item),
            Method("prevItem", prev_item),
            Method("draw", draw),
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let new_items: Value;
        u.base_send(this, "survarium.messages.MessageAccept", "configUI", &[])?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("goto_shop")],
            )?,
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("close")],
            )?,
        )?;
        u.send(
            u.get(this, "btnPrev")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "prevItem")?],
        )?;
        u.send(
            u.get(this, "btnNext")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "nextItem")?],
        )?;
        u.send(
            u.get(this, "itemsTileList")?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "onListIndexChange")?],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.send(
                u.get(this, "factionIcon")?,
                "gotoAndStop",
                &[u.path(this, &["_data", "faction_id"])?],
            )?;
            new_items = u.path(this, &["_data", "items"])?;
            u.set(
                u.get(this, "itemsTileList")?,
                "dataProvider",
                u.construct(u.class("scaleform.clik.data.DataProvider")?, &[new_items])?,
            )?;
            u.set(u.get(this, "itemsTileList")?, "selectedIndex", Number(0.0))?;
            u.set(
                u.get(this, "textFieldUnlocked")?,
                "text",
                u.add(&[
                    u.string(u.get(new_items, "length")?),
                    u.text(" "),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("new_items_unlocked")],
                    )?,
                ]),
            )?;
            u.set(
                u.get(this, "textFieldLabel")?,
                "text",
                u.path(this, &["_data", "text"])?,
            )?;
        }
        Ok(Undefined)
    }

    fn on_list_index_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "_data")?,
                "dictId",
                u.path(e, &["itemData", "dictId"])?,
            )?;
        }
        Ok(Undefined)
    }

    fn next_item(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(
            u.path(this, &["itemsTileList", "selectedIndex"])?,
            Number((u.number(u.path(this, &["itemsTileList", "dataProvider", "length"])?)) - (1.0)),
        ) {
            {
                let target_obj = u.get(this, "itemsTileList")?;
                u.set(
                    target_obj,
                    "selectedIndex",
                    u.plus(u.get(target_obj, "selectedIndex")?, Number(1.0)),
                )?
            };
        }
        Ok(Undefined)
    }

    fn prev_item(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(
            u.path(this, &["itemsTileList", "selectedIndex"])?,
            Number(0.0),
        ) {
            {
                let target_obj = u.get(this, "itemsTileList")?;
                u.set(
                    target_obj,
                    "selectedIndex",
                    Number((u.number(u.get(target_obj, "selectedIndex")?)) - (1.0)),
                )?
            };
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
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "OPEN")?])?],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?, u.text("yes"), u.get(this, "_data")?],
        )?;
        Ok(Undefined)
    }
}

pub mod message_faction_unlock {
    use super::*;
    pub const MESSAGE_FACTION_UNLOCK: Panel = Panel {
        name: "survarium.messages.MessageFactionUnlock",
        base: "survarium.messages.MessageInfoBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnAccept", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldSender", Kind::Reference),
            Field("icon", Kind::Reference),
            Field("iconLeft", Kind::Reference),
            Field("iconRight", Kind::Reference),
            Field("background", Kind::Reference),
            Field("_tweens", Kind::Reference),
            Field("_mWidth", Kind::Uint),
            Field("_mHeight", Kind::Uint),
            Read("height", get_height),
            Read("width", get_width),
            Method("configUI", config_ui),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: Some(build),
    };

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_mWidth")?)))
    }

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_mHeight")?)))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "textFieldLabel")?,
            "defaultTextFormat",
            u.send(u.get(this, "textFieldLabel")?, "getTextFormat", &[])?,
        )?;
        u.set(
            u.get(this, "textFieldSender")?,
            "defaultTextFormat",
            u.send(u.get(this, "textFieldSender")?, "getTextFormat", &[])?,
        )?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "text",
            u.path(this, &["_data", "text"])?,
        )?;
        u.set(
            u.get(this, "textFieldSender")?,
            "text",
            u.path(this, &["_data", "factionLabel"])?,
        )?;
        let animation_length = Number(f64::from(u.int(Number(12500.0)) as u32));
        u.set(u.get(this, "icon")?, "x", Number(231.85))?;
        u.set(u.get(this, "icon")?, "y", Number(110.75))?;
        u.set(u.get(this, "icon")?, "scaleX", Number(0.623291015625))?;
        u.set(u.get(this, "icon")?, "scaleY", Number(0.623291015625))?;
        u.set(u.get(this, "icon")?, "alpha", Number(0.140625))?;
        u.set(u.get(this, "iconRight")?, "x", Number(319.1))?;
        u.set(u.get(this, "iconRight")?, "y", Number(-150.25))?;
        u.set(u.get(this, "iconRight")?, "scaleX", Number(2.5380859375))?;
        u.set(u.get(this, "iconRight")?, "scaleY", Number(2.5380859375))?;
        u.set(u.get(this, "iconRight")?, "alpha", Number(0.12109375))?;
        u.set(u.get(this, "iconLeft")?, "x", Number(-105.2))?;
        u.set(u.get(this, "iconLeft")?, "y", Number(-25.45))?;
        u.set(
            u.get(this, "iconLeft")?,
            "scaleX",
            Number(1.5803680419921875),
        )?;
        u.set(
            u.get(this, "iconLeft")?,
            "scaleY",
            Number(1.5803680419921875),
        )?;
        u.set(u.get(this, "iconLeft")?, "alpha", Number(0.1015625))?;
        let ease = u.record(&[(
            "ease",
            u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
        )]);
        u.put(
            u.get(this, "_tweens")?,
            Number(0.0),
            u.construct(
                u.class("scaleform.clik.motion.Tween")?,
                &[
                    animation_length,
                    u.get(this, "icon")?,
                    u.record(&[
                        ("x", Number(141.95)),
                        ("y", Number(0.35)),
                        ("scaleX", Number(1.4284820556640625)),
                        ("scaleY", Number(1.4284820556640625)),
                        ("alpha", Number(0.0703125)),
                    ]),
                    ease,
                ],
            )?,
        )?;
        u.put(
            u.get(this, "_tweens")?,
            Number(1.0),
            u.construct(
                u.class("scaleform.clik.motion.Tween")?,
                &[
                    animation_length,
                    u.get(this, "iconRight")?,
                    u.record(&[
                        ("x", Number(383.0)),
                        ("y", Number(56.5)),
                        ("scaleX", Number(1.0101318359375)),
                        ("scaleY", Number(1.0101318359375)),
                        ("alpha", Number(0.1796875)),
                    ]),
                    ease,
                ],
            )?,
        )?;
        u.put(
            u.get(this, "_tweens")?,
            Number(2.0),
            u.construct(
                u.class("scaleform.clik.motion.Tween")?,
                &[
                    animation_length,
                    u.get(this, "iconLeft")?,
                    u.record(&[
                        ("x", Number(39.4)),
                        ("y", Number(110.55)),
                        ("scaleX", Number(0.5766448974609375)),
                        ("scaleY", Number(0.5766448974609375)),
                        ("alpha", Number(0.12109375)),
                    ]),
                    ease,
                ],
            )?,
        )?;
        u.base_send(this, "survarium.messages.MessageInfoBase", "configUI", &[])?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "btnAccept")?, u.text("ok")],
        )?;
        u.send(
            u.get(this, "iconLeft")?,
            "gotoAndStop",
            &[u.path(this, &["_data", "faction_id"])?],
        )?;
        u.send(
            u.get(this, "iconRight")?,
            "gotoAndStop",
            &[u.path(this, &["_data", "faction_id"])?],
        )?;
        u.send(
            u.get(this, "icon")?,
            "gotoAndStop",
            &[u.path(this, &["_data", "faction_id"])?],
        )?;
        u.send(
            u.get(this, "background")?,
            "gotoAndStop",
            &[u.path(this, &["_data", "faction_id"])?],
        )?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageAccept")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        {
            let target_obj = u.get(this, "btnAccept")?;
            u.set(
                target_obj,
                "y",
                Number((u.number(u.get(target_obj, "y")?)) - (5.0)),
            )?
        };
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.messages.MessageInfoBase",
            "onMessageAccept",
            &[],
        )?;
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_tweens", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.put(u.get(this, "_tweens")?, i, Null)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_tweens", u.list(&[]))?;
        u.set(this, "_mWidth", Number(581.0))?;
        u.set(this, "_mHeight", Number(414.0))?;
        u.base_init(this, "survarium.messages.MessageInfoBase", &[])?;
        Ok(Undefined)
    }
}

pub mod message_info_accept {
    use super::*;
    pub const MESSAGE_INFO_ACCEPT: Panel = Panel {
        name: "survarium.messages.MessageInfoAccept",
        base: "survarium.messages.MessageInfoBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnAccept", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textField", Kind::Reference),
            Method("configUI", config_ui),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("no_faction_button_label")],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("no_faction_message_label")],
            )?,
        )?;
        u.base_send(this, "survarium.messages.MessageInfoBase", "configUI", &[])?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageAccept")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(
            u.get(this, "textField")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("no_faction_message_text")],
            )?,
        )?;
        Ok(Undefined)
    }
}

pub mod message_info_base {
    use super::*;
    pub const MESSAGE_INFO_BASE: Panel = Panel {
        name: "survarium.messages.MessageInfoBase",
        base: "survarium.messages.MessageBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("cleanUp", clean_up),
            Method("handleInput", handle_input),
            Method("configUI", config_ui),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: Some(build),
    };

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageBase", "cleanUp", &[])?;
        u.send(
            this,
            "removeEventListener",
            &[u.text("input"), u.get(this, "handleInput")?],
        )?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                0
            } else {
                1
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyUp")) {
                    u.send(this, "onMessageAccept", &[])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageBase", "configUI", &[])?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?],
        )?;
        if (u.truth(u.get(this, "_data")?))
            && (u.is(
                u.path(this, &["_data", "acceptCallback"])?,
                u.class("Function")?,
            ))
        {
            u.send(u.get(this, "_data")?, "acceptCallback", &[])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.messages.MessageBase", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(13.0)],
        )?;
        Ok(Undefined)
    }
}

pub mod message_no_close {
    use super::*;
    pub const MESSAGE_NO_CLOSE: Panel = Panel {
        name: "survarium.messages.MessageNoClose",
        base: "survarium.messages.MessageBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_text", Kind::String),
            Field("textOffset", Kind::Uint),
            Field("_message", Kind::Reference),
            Field("_body", Kind::Reference),
            Method("cleanUp", clean_up),
            Write("text", set_text),
            Read("text", get_text),
            Method("_startDrag", _start_drag),
            Method("_endDrag", _end_drag),
            Method("resize", resize),
        ],
        start: None,
        create: Some(build),
    };

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageBase", "cleanUp", &[])?;
        u.send(
            u.get(this, "_body")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "_startDrag")?,
            ],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "_endDrag")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_text", value)?;
        u.set(u.get(this, "_message")?, "text", u.get(this, "_text")?)?;
        u.send(this, "resize", &[])?;
        Ok(Undefined)
    }

    fn get_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn _start_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "parent")?) {
            u.send(u.get(this, "parent")?, "addChild", &[this])?;
        }
        u.send(this, "startDrag", &[])?;
        Ok(Undefined)
    }

    fn _end_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stopDrag", &[])?;
        Ok(Undefined)
    }

    fn resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            u.path(this, &["_message", "height"])?,
            Number(400.0),
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_message")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            )?;
            u.set(u.get(this, "_message")?, "height", Number(400.0))?;
        } else {
            u.set(
                u.get(this, "_message")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
            )?;
        }
        u.set(
            u.get(this, "_body")?,
            "height",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.plus(u.path(this, &["_message", "height"])?, Number(40.0)),
                    Number(80.0),
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_text", u.text("Hello I am test"))?;
        u.set(this, "textOffset", Number(32.0))?;
        u.set(this, "_message", u.construct(u.class("TextField")?, &[])?)?;
        u.set(
            this,
            "_body",
            u.construct(u.class("MessageSmallBackground")?, &[])?,
        )?;
        u.base_init(this, "survarium.messages.MessageBase", &[])?;
        u.send(this, "addChild", &[u.get(this, "_body")?])?;
        u.set(u.get(this, "_message")?, "x", u.get(this, "textOffset")?)?;
        u.set(u.get(this, "_message")?, "y", u.get(this, "textOffset")?)?;
        u.set(
            u.get(this, "_message")?,
            "width",
            Number(
                (u.number(u.path(this, &["_body", "width"])?))
                    - ((u.number(u.get(this, "textOffset")?)) * (2.0)),
            ),
        )?;
        u.send(this, "addChild", &[u.get(this, "_message")?])?;
        u.send(
            u.get(this, "_body")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "_startDrag")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "_endDrag")?,
            ],
        )?;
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
        u.set(u.get(this, "_message")?, "filters", filters)?;
        u.set(u.get(this, "_message")?, "defaultTextFormat", fr_label)?;
        u.set(u.get(this, "_message")?, "wordWrap", Flag(true))?;
        u.set(u.get(this, "_message")?, "multiline", Flag(true))?;
        u.set(
            u.get(this, "_message")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(u.get(this, "_message")?, "selectable", Flag(false))?;
        u.set(u.get(this, "_message")?, "mouseEnabled", Flag(false))?;
        u.set(this, "text", u.get(this, "_text")?)?;
        Ok(Undefined)
    }
}

pub mod message_player_info {
    use super::*;
    pub const MESSAGE_PLAYER_INFO: Panel = Panel {
        name: "survarium.messages.MessagePlayerInfo",
        base: "survarium.messages.MessageInfoBase",
        interfaces: &[],
        shared: &[Field("SKILLS_GAP", Kind::Number)],
        instance: &[
            Field("btnAccept", Kind::Reference),
            Field("playerProfile", Kind::Reference),
            Field("profileSelector", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldNickname", Kind::Reference),
            Field("_skills", Kind::Reference),
            Field("_btnSkills", Kind::Reference),
            Method("configUI", config_ui),
            Method("onProfileSelected", on_profile_selected),
            Method("addSkills", add_skills),
            Read("skillsWindow", get_skills_window),
            Method("toggleSkills", toggle_skills),
            Method("onSkillsClosed", on_skills_closed),
            Method("centre", centre),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageInfoBase", "configUI", &[])?;
        let profile_selector_rendrer = u.cast(
            u.builtin(Builtin::Definition, &[u.text("SrvProfileSelector")])?,
            u.class("Class")?,
        );
        u.set(
            this,
            "profileSelector",
            u.construct(profile_selector_rendrer, &[])?,
        )?;
        u.set(u.get(this, "profileSelector")?, "local", Flag(false))?;
        u.send(
            u.cast(u.get(this, "playerProfile")?, u.class("MovieClip")?),
            "addChild",
            &[u.get(this, "profileSelector")?],
        )?;
        u.send(
            u.get(this, "playerProfile")?,
            "registerInventory",
            &[u.path(this, &["_data", "inventoryList"])?],
        )?;
        u.send(
            u.get(this, "profileSelector")?,
            "setupProfiles",
            &[u.path(this, &["_data", "profiles"])?],
        )?;
        u.send(
            u.get(this, "profileSelector")?,
            "addEventListener",
            &[u.text("profileSelected"), u.get(this, "onProfileSelected")?],
        )?;
        u.send(
            u.get(this, "profileSelector")?,
            "selectProfile",
            &[Number(0.0)],
        )?;
        u.set(u.get(this, "profileSelector")?, "x", Number(9.0))?;
        u.set(u.get(this, "profileSelector")?, "y", Number(42.0))?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("close")],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("player_info_label")],
            )?,
        )?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageAccept")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(
            u.get(this, "textFieldNickname")?,
            "text",
            u.path(this, &["_data", "nickname"])?,
        )?;
        u.send(this, "addSkills", &[])?;
        Ok(Undefined)
    }

    fn on_profile_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let kit = u.send(
            u.get(this, "profileSelector")?,
            "getSelectedProfileData",
            &[],
        )?;
        u.send(
            u.get(this, "playerProfile")?,
            "showKitPockets",
            &[u.send(u.class("survarium.controls.PocketRules")?, "ofKit", &[kit])?],
        )?;
        u.send(u.get(this, "playerProfile")?, "fillProfileItems", &[kit])?;
        Ok(Undefined)
    }

    fn add_skills(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_skills",
            u.send(
                u.class("survarium.char.CharWindow")?,
                "othersWindow",
                &[u.path(this, &["_data", "skills"])?],
            )?,
        )?;
        if u.get(this, "_skills")?.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_skills")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CLOSE")?,
                u.get(this, "onSkillsClosed")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(
            this,
            "_btnSkills",
            u.construct(
                u.cast(
                    u.builtin(
                        Builtin::Definition,
                        &[u.builtin(Builtin::ClassName, &[u.get(this, "btnAccept")?])?],
                    )?,
                    u.class("Class")?,
                ),
                &[],
            )?,
        )?;
        u.set(u.get(this, "_btnSkills")?, "name", u.text("btnSkills"))?;
        u.set(
            u.get(this, "_btnSkills")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_skills")],
            )?,
        )?;
        u.set(
            u.get(this, "_btnSkills")?,
            "width",
            u.path(this, &["btnAccept", "width"])?,
        )?;
        u.set(
            u.get(this, "_btnSkills")?,
            "height",
            u.path(this, &["btnAccept", "height"])?,
        )?;
        let middle = Number(u.number(u.plus(
            u.path(this, &["btnAccept", "x"])?,
            Number((u.number(u.path(this, &["btnAccept", "width"])?)) / (2.0)),
        )));
        u.set(
            u.get(this, "_btnSkills")?,
            "x",
            Number(f64::from(u.int(Number(
                ((u.number(middle))
                    - ((u.number(u.get(
                        u.class("survarium.messages.MessagePlayerInfo")?,
                        "SKILLS_GAP",
                    )?)) / (2.0)))
                    - (u.number(u.path(this, &["btnAccept", "width"])?)),
            )))),
        )?;
        u.set(
            u.get(this, "_btnSkills")?,
            "y",
            u.path(this, &["btnAccept", "y"])?,
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "x",
            Number(f64::from(u.int(u.plus(
                middle,
                Number(
                    (u.number(u.get(
                        u.class("survarium.messages.MessagePlayerInfo")?,
                        "SKILLS_GAP",
                    )?)) / (2.0),
                ),
            )))),
        )?;
        u.send(
            u.get(this, "_btnSkills")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "toggleSkills")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addChildAt",
            &[
                u.get(this, "_btnSkills")?,
                u.send(this, "getChildIndex", &[u.get(this, "btnAccept")?])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn get_skills_window(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_skills")
    }

    fn toggle_skills(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let own: Value;
        if u.equals(u.path(this, &["_skills", "parent"])?, this) {
            u.send(this, "removeChild", &[u.get(this, "_skills")?])?;
        } else {
            own = u.send(this, "getBounds", &[this])?;
            u.set(u.get(this, "_skills")?, "visible", Flag(true))?;
            u.set(
                u.get(this, "_skills")?,
                "x",
                u.plus(
                    u.get(own, "right")?,
                    u.get(
                        u.class("survarium.messages.MessagePlayerInfo")?,
                        "SKILLS_GAP",
                    )?,
                ),
            )?;
            u.set(u.get(this, "_skills")?, "y", u.get(own, "top")?)?;
            u.send(this, "addChild", &[u.get(this, "_skills")?])?;
        }
        u.send(this, "centre", &[])?;
        Ok(Undefined)
    }

    fn on_skills_closed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.path(this, &["_skills", "parent"])?, this) {
            u.send(this, "removeChild", &[u.get(this, "_skills")?])?;
        }
        u.set(u.get(this, "_skills")?, "visible", Flag(true))?;
        u.send(this, "centre", &[])?;
        Ok(Undefined)
    }

    fn centre(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "stage")?.missing() {
            return Ok(Undefined);
        }
        let bounds = u.send(this, "getRect", &[u.get(this, "stage")?])?;
        u.set(
            this,
            "x",
            Number(f64::from(u.int(Number(
                (u.number(u.plus(
                    u.get(this, "x")?,
                    Number((u.number(u.path(this, &["stage", "stageWidth"])?)) / (2.0)),
                ))) - (u.number(u.plus(
                    u.get(bounds, "x")?,
                    Number((u.number(u.get(bounds, "width")?)) / (2.0)),
                ))),
            )))),
        )?;
        u.set(
            this,
            "y",
            Number(f64::from(u.int(Number(
                (u.number(u.plus(
                    u.get(this, "y")?,
                    Number((u.number(u.path(this, &["stage", "stageHeight"])?)) / (2.0)),
                ))) - (u.number(u.plus(
                    u.get(bounds, "y")?,
                    Number((u.number(u.get(bounds, "height")?)) / (2.0)),
                ))),
            )))),
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SKILLS_GAP", Number(12.0))?;
        Ok(Undefined)
    }
}

pub mod message_player_rank {
    use super::*;
    pub const MESSAGE_PLAYER_RANK: Panel = Panel {
        name: "survarium.messages.MessagePlayerRank",
        base: "survarium.messages.MessageAccept",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldLabelGold", Kind::Reference),
            Field("textFieldLabelPoints", Kind::Reference),
            Field("icon", Kind::Reference),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageAccept", "configUI", &[])?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.string(u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("open")],
                    )?,
                    u.text(" «"),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("character")],
                    )?,
                    u.text("»"),
                ])),
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("close")],
            )?,
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.send(u.get(this, "icon")?, "gotoAndStop", &[Number(1.0)])?;
            u.set(
                u.get(this, "textFieldLabel")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("new_level_reached")],
                )?,
            )?;
            u.set(
                u.get(this, "textFieldLabelGold")?,
                "text",
                u.add(&[
                    u.path(this, &["_data", "reward_amount"])?,
                    u.text(" "),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("regular_money")],
                    )?,
                ]),
            )?;
            u.set(
                u.get(this, "textFieldLabelGold")?,
                "textColor",
                Number(12498861.0),
            )?;
            u.set(
                u.get(this, "icon")?,
                "visible",
                u.set(
                    u.get(this, "textFieldLabelGold")?,
                    "visible",
                    Flag(u.compare(
                        u.path(this, &["_data", "reward_amount"])?,
                        Number(0.0),
                        Comparison::Greater,
                    )),
                )?,
            )?;
            u.set(
                u.get(this, "textFieldLabelPoints")?,
                "text",
                u.add(&[
                    u.text("+1"),
                    u.text(" "),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("point")],
                    )?,
                ]),
            )?;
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
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?, u.text("no")],
        )?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_data")?) {
            if u.is(u.path(this, &["_data", "onYes"])?, u.class("Function")?) {
                u.send(u.get(this, "_data")?, "onYes", &[])?;
            }
            u.set(u.get(this, "_data")?, "onNo", Null)?;
            u.set(u.get(this, "_data")?, "onYes", Null)?;
        }
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "OPEN")?])?],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?, u.text("yes"), u.get(this, "_data")?],
        )?;
        Ok(Undefined)
    }
}

pub mod message_quest_info {
    use super::*;
    pub const MESSAGE_QUEST_INFO: Panel = Panel {
        name: "survarium.messages.MessageQuestInfo",
        base: "survarium.messages.MessageInfoBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("questRender", Kind::Reference),
            Field("btnAccept", Kind::Reference),
            Method("configUI", config_ui),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageInfoBase", "configUI", &[])?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageAccept")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.set(u.get(this, "_data")?, "useMultiplier", Flag(false))?;
            u.send(
                u.get(this, "questRender")?,
                "setData",
                &[u.get(this, "_data")?],
            )?;
            u.set(u.get(this, "btnAccept")?, "label", u.text("OK"))?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "questRender",
            u.construct(u.class("SrvQuestItemInfo")?, &[])?,
        )?;
        u.base_init(this, "survarium.messages.MessageInfoBase", &[])?;
        u.send(this, "addChild", &[u.get(this, "questRender")?])?;
        if !(u.truth(u.get(this, "btnAccept")?)) {
            u.set(
                this,
                "btnAccept",
                u.construct(u.class("SrvButtonSkinned")?, &[])?,
            )?;
            u.send(this, "addChild", &[u.get(this, "btnAccept")?])?;
        }
        u.set(
            u.get(this, "btnAccept")?,
            "y",
            Number(((285.0) - (u.number(u.path(this, &["btnAccept", "height"])?))) - (10.0)),
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "x",
            Number(((579.0) - (u.number(u.path(this, &["btnAccept", "width"])?))) / (2.0)),
        )?;
        Ok(Undefined)
    }
}

pub mod message_rename {
    use super::*;
    pub const MESSAGE_RENAME: Panel = Panel {
        name: "survarium.messages.MessageRename",
        base: "survarium.messages.MessageBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldLabel", Kind::Reference),
            Field("btnAccept", Kind::Reference),
            Field("btnCancel", Kind::Reference),
            Field("textInput", Kind::Reference),
            Field("MIN_CHARS", Kind::Int),
            Field("MAX_CHARS", Kind::Int),
            Method("handleInput", handle_input),
            Method("close", close),
            Method("configUI", config_ui),
            Method("onFocusRender", on_focus_render),
            Method("requestKeyValidation", request_key_validation),
            Method("updatePromo", update_promo),
            Method("checkLocalKeyValidation", check_local_key_validation),
            Method("onMessageCancel", on_message_cancel),
            Method("cancelByEsc", cancel_by_esc),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: Some(build),
    };

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                0
            } else if case_value == u.get(u.class("Keyboard")?, "BACKSPACE")? {
                1
            } else {
                2
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyUp")) {
                    u.send(this, "onMessageAccept", &[Null])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.equals(u.get(details, "value")?, u.text("keyUp"))
                    && u.is(
                        Flag(!(u.truth(u.path(this, &["stage", "focus"])?))),
                        u.class("TextField")?,
                    )
                {
                    u.send(this, "onMessageCancel", &[Null])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onMessageCancel", &[Null])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageBase", "configUI", &[])?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "text",
            u.path(this, &["_data", "windowLabel"])?,
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.path(this, &["_data", "acceptLabel"])?,
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "label",
            u.path(this, &["_data", "cancelLabel"])?,
        )?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageAccept")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "btnCancel")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageCancel")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "textInput")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "updatePromo")?,
            ],
        )?;
        u.set(this, "tabEnabled", Flag(true))?;
        u.set(
            u.get(this, "textInput")?,
            "maxChars",
            u.get(this, "MAX_CHARS")?,
        )?;
        u.set(
            u.get(this, "textInput")?,
            "defaultText",
            u.path(this, &["_data", "defaultText"])?,
        )?;
        u.set(
            u.get(this, "textInput")?,
            "text",
            u.path(this, &["_data", "currentName"])?,
        )?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onFocusRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_focus_render(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            this,
            "removeEventListener",
            &[u.get(event, "type")?, u.get(this, "onFocusRender")?],
        )?;
        u.set(u.get(this, "stage")?, "focus", u.get(this, "textInput")?)?;
        u.send(
            u.path(this, &["textInput", "textField"])?,
            "setSelection",
            &[
                Number(0.0),
                u.path(this, &["textInput", "textField", "text", "length"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn request_key_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        u.set(u.get(this, "textInput")?, "enabled", Flag(false))?;
        if u.is(u.path(this, &["_data", "accept"])?, u.class("Function")?) {
            u.send(
                u.get(this, "_data")?,
                "accept",
                &[u.path(this, &["textInput", "text"])?],
            )?;
        } else {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.path(this, &["_data", "externalInterface"])?,
                    u.path(this, &["_data", "externalData"])?,
                    u.path(this, &["textInput", "text"])?,
                ],
            )?;
        }
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?, u.text("yes")],
        )?;
        Ok(Undefined)
    }

    fn update_promo(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        _ = u.coerce(u.path(this, &["textInput", "text"])?, Kind::String);
        u.set(
            u.get(this, "btnAccept")?,
            "enabled",
            u.send(this, "checkLocalKeyValidation", &[])?,
        )?;
        Ok(Undefined)
    }

    fn check_local_key_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let new_name = u.coerce(u.path(this, &["textInput", "text"])?, Kind::String);
        if u.equals(u.get(new_name, "length")?, Number(0.0)) {
            return Ok(Flag(u.path(this, &["_data", "allowEmpty"])? == Flag(true)));
        }
        Ok(Flag(u.truth({
            let test = Flag(u.compare(
                u.get(new_name, "length")?,
                u.get(this, "MIN_CHARS")?,
                Comparison::GreaterEqual,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.get(new_name, "length")?,
                    u.get(this, "MAX_CHARS")?,
                    Comparison::LessEqual,
                ))
            }
        })))
    }

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?, u.text("no")],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[u.text("input"), u.get(this, "handleInput")?],
        )?;
        Ok(Undefined)
    }

    fn cancel_by_esc(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onMessageCancel", &[Null])?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.path(this, &["btnAccept", "enabled"])?)) {
            return Ok(Undefined);
        }
        u.send(this, "requestKeyValidation", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MIN_CHARS", Number(3.0))?;
        u.set(this, "MAX_CHARS", Number(16.0))?;
        u.base_init(this, "survarium.messages.MessageBase", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(13.0)],
        )?;
        Ok(Undefined)
    }
}

pub mod message_reroll_item {
    use super::*;
    pub const MESSAGE_REROLL_ITEM: Panel = Panel {
        name: "survarium.messages.MessageRerollItem",
        base: "survarium.messages.MessageAccept",
        interfaces: &[],
        shared: &[
            Field("SHOW_CARD", Kind::String),
            Field("HIDE_CARD", Kind::String),
            Method("optionOf", option_of),
            Method("rowOf", row_of),
            Field("DESCRIPTION_MARGIN", Kind::Number),
            Method("modifierArgument", modifier_argument),
        ],
        instance: &[
            Field("lockedHint", Kind::Reference),
            Field("buttonReroll", Kind::Reference),
            Field("buttonCraft", Kind::Reference),
            Field("sellerIcon", Kind::Reference),
            Field("background", Kind::Reference),
            Field("lockBackground", Kind::Reference),
            Field("rankIcon", Kind::Reference),
            Field("corners", Kind::Reference),
            Field("buttonsBack", Kind::Reference),
            Field("rerollContainer", Kind::Reference),
            Field("wheels", Kind::Reference),
            Field("checkBoxRegularCost", Kind::Reference),
            Field("checkBoxPremiumCost", Kind::Reference),
            Field("_price", Kind::Reference),
            Field("iconSlot", Kind::Reference),
            Field("labelText", Kind::Reference),
            Field("labelItemName", Kind::Reference),
            Field("itemName", Kind::Reference),
            Field("labelChooseModifier", Kind::Reference),
            Field("labelChooseModifier2", Kind::Reference),
            Field("decriptionLabel", Kind::Reference),
            Field("decriptionTimerLabel", Kind::Reference),
            Field("modifiersList", Kind::Reference),
            Field("modifiersList2", Kind::Reference),
            Field("itemRenderer", Kind::Reference),
            Field("_rerollCost", Kind::Int),
            Field("_itemId", Kind::Uint),
            Field("_modifierSelection", Kind::Any),
            Field("_preview", Kind::Reference),
            Field("_ready", Kind::Boolean),
            Method("cleanUp", clean_up),
            Read("cardItem", get_card_item),
            Method("onItemOver", on_item_over),
            Method("onItemOut", on_item_out),
            Method("configUI", config_ui),
            Method("updateReroll", update_reroll),
            Method("displayOffer", display_offer),
            Method("updateModifiers", update_modifiers),
            Method("showModifiers", show_modifiers),
            Method("checkAcceptButton", check_accept_button),
            Method("showModifierSelection", show_modifier_selection),
            Field("_possible", Kind::Reference),
            Method("selectChanged", select_changed),
            Method("onModifierOver", on_modifier_over),
            Method("onListOut", on_list_out),
            Field("_stockPanel", Kind::Reference),
            Field("_stockPriceY", Kind::Number),
            Method("fitDescription", fit_description),
            Method("setChooseReollOptionState", set_choose_reoll_option_state),
            Method("lockWindow", lock_window),
            Method("onMessageAccept", on_message_accept),
            Method("choose", choose),
            Method("onMessageCancel", on_message_cancel),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_preview", Null)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[
                    u.get(
                        u.class("survarium.messages.MessageRerollItem")?,
                        "HIDE_CARD",
                    )?,
                    Flag(true),
                ],
            )?],
        )?;
        if u.truth(u.get(this, "_possible")?) {
            u.send(u.get(this, "_possible")?, "dispose", &[])?;
        }
        u.set(u.get(this, "itemRenderer")?, "data", Null)?;
        u.base_send(this, "survarium.messages.MessageAccept", "cleanUp", &[])?;
        Ok(Undefined)
    }

    fn get_card_item(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(u.get(this, "itemRenderer")?, "data")
    }

    fn on_item_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.path(this, &["itemRenderer", "data"])?.missing() {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("Event")?,
                    &[
                        u.get(
                            u.class("survarium.messages.MessageRerollItem")?,
                            "SHOW_CARD",
                        )?,
                        Flag(true),
                    ],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn on_item_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[
                    u.get(
                        u.class("survarium.messages.MessageRerollItem")?,
                        "HIDE_CARD",
                    )?,
                    Flag(true),
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let modifiers: Value;
        let modifier_count: Value;
        let options: Value;
        let icon_container: Value;
        let mut i: Value;
        let mut modifier: Value;
        let cursor: Value;
        let renderer_class = u.cast(
            u.builtin(Builtin::Definition, &[u.text("SrvItemRendererFull")])?,
            u.class("Class")?,
        );
        u.set(this, "itemRenderer", u.construct(renderer_class, &[])?)?;
        u.set(u.get(this, "itemRenderer")?, "x", Number(10.0))?;
        u.set(u.get(this, "itemRenderer")?, "y", Number(42.0))?;
        u.send(
            u.get(this, "itemRenderer")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "onItemOver")?,
            ],
        )?;
        u.send(
            u.get(this, "itemRenderer")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "onItemOut")?,
            ],
        )?;
        u.send(
            u.path(this, &["itemRenderer", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["itemRenderer", "graphics"])?,
            "drawRect",
            &[
                u.path(this, &["itemRenderer", "iconRenderer", "x"])?,
                u.path(this, &["itemRenderer", "iconRenderer", "y"])?,
                u.path(this, &["itemRenderer", "iconRenderer", "width"])?,
                u.path(this, &["itemRenderer", "iconRenderer", "height"])?,
            ],
        )?;
        u.send(u.path(this, &["itemRenderer", "graphics"])?, "endFill", &[])?;
        u.send(
            this,
            "addChildAt",
            &[
                u.get(this, "itemRenderer")?,
                Number((u.number(u.get(this, "numChildren")?)) - (3.0)),
            ],
        )?;
        u.base_send(this, "survarium.messages.MessageAccept", "configUI", &[])?;
        u.send(u.get(this, "modifiersList")?, "setMaxFit", &[Flag(true)])?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("reroll")],
            )?,
        )?;
        u.set(u.get(this, "lockedHint")?, "visible", Flag(false))?;
        u.set(this, "tabEnabled", Flag(true))?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "wheels")?,
                "visible",
                u.set(u.get(this, "lockBackground")?, "visible", Flag(false))?,
            )?;
            u.send(u.get(this, "wheels")?, "playAnimation", &[Flag(false)])?;
            u.send(
                u.class("scaleform.gfx.TextFieldEx")?,
                "setVerticalAlign",
                &[u.get(this, "decriptionLabel")?, u.text("center")],
            )?;
            u.set(
                u.get(this, "labelText")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("item_modification")],
                )?,
            )?;
            u.set(
                u.get(this, "labelChooseModifier")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("choose_modifier")],
                )?,
            )?;
            u.set(
                u.get(this, "decriptionLabel")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_reroll_description")],
                )?,
            )?;
            u.set(u.get(this, "decriptionTimerLabel")?, "visible", Flag(false))?;
            u.set(
                u.get(this, "labelChooseModifier2")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("choose_modifier")],
                )?,
            )?;
            u.send(this, "fitDescription", &[])?;
            u.set(
                this,
                "_price",
                u.construct(
                    u.class("survarium.controls.SilverPrice")?,
                    &[
                        u.get(this, "checkBoxRegularCost")?,
                        u.plus(
                            u.path(this, &["background", "x"])?,
                            Number((u.number(u.path(this, &["background", "width"])?)) / (2.0)),
                        ),
                    ],
                )?,
            )?;
            u.set(u.get(this, "checkBoxPremiumCost")?, "visible", Flag(false))?;
            u.set(
                u.get(this, "labelChooseModifier2")?,
                "visible",
                u.set(u.get(this, "modifiersList2")?, "visible", Flag(false))?,
            )?;
            u.set(u.get(this, "itemRenderer")?, "data", u.get(this, "_data")?)?;
            u.set(this, "_itemId", u.path(this, &["_data", "itemId"])?)?;
            if !(u.truth(u.get(this, "_possible")?)) {
                u.set(
                    this,
                    "_possible",
                    u.construct(u.class("survarium.item.PossibleModifiers")?, &[])?,
                )?;
            }
            u.set(u.get(this, "_possible")?, "item", u.get(this, "_data")?)?;
            modifiers = u.cast(u.path(this, &["_data", "modifiers"])?, u.class("Array")?);
            if u.truth(modifiers) {
                modifier_count = Number(f64::from(u.int(u.get(modifiers, "length")?) as u32));
                options = u.list(&[]);
                icon_container = u.send(
                    u.class("survarium.data.IconContainer")?,
                    "getInstance",
                    &[u.text("modifiers")],
                )?;
                i = Number(0.0);

                while u.compare(i, modifier_count, Comparison::Less) {
                    u.iteration()?;
                    modifier = u.at(modifiers, i)?;
                    if !(u.truth(u.get(modifier, "isDefault")?)) {
                        u.send(
                            options,
                            "push",
                            &[u.send(
                                u.class("survarium.messages.MessageRerollItem")?,
                                "optionOf",
                                &[modifier, icon_container],
                            )?],
                        )?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
                u.set(
                    u.get(this, "modifiersList")?,
                    "dataProvider",
                    u.construct(u.class("scaleform.clik.data.DataProvider")?, &[options])?,
                )?;
            }
            u.send(
                u.get(this, "modifiersList")?,
                "addEventListener",
                &[u.text("clikIndexChange"), u.get(this, "checkAcceptButton")?],
            )?;
            u.send(
                u.get(this, "modifiersList")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                    u.get(this, "onModifierOver")?,
                ],
            )?;
            u.send(
                u.get(this, "modifiersList")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "onListOut")?,
                ],
            )?;
            u.send(
                u.get(this, "modifiersList2")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                    u.get(this, "onModifierOver")?,
                ],
            )?;
            u.send(
                u.get(this, "modifiersList2")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "onListOut")?,
                ],
            )?;
            u.send(
                u.get(this, "modifiersList2")?,
                "addEventListener",
                &[u.text("clikIndexChange"), u.get(this, "checkAcceptButton")?],
            )?;
            u.send(this, "setChooseReollOptionState", &[Flag(false)])?;
            cursor = u.send(
                u.class("survarium.item.RerollPreview")?,
                "state",
                &[u.get(this, "_itemId")?],
            )?;
            if u.truth(cursor) {
                u.set(this, "_rerollCost", u.get(cursor, "cost")?)?;
                u.set(u.get(this, "_price")?, "cost", u.get(this, "_rerollCost")?)?;
                u.set(this, "_ready", Flag(!(u.truth(u.get(cursor, "paid")?))))?;
                if u.truth(u.get(cursor, "mods")?) {
                    u.send(
                        this,
                        "showModifiers",
                        &[u.record(&[
                            ("regular_cost", u.get(this, "_rerollCost")?),
                            ("modifiers", u.get(cursor, "mods")?),
                        ])],
                    )?;
                }
                if u.truth(u.get(cursor, "choices")?) {
                    u.set(
                        u.get(this, "modifiersList")?,
                        "selectedIndex",
                        u.get(cursor, "index")?,
                    )?;
                    u.set(this, "_preview", u.get(cursor, "choices")?)?;
                    u.send(this, "displayOffer", &[u.get(this, "_preview")?])?;
                }
            }
        }
        u.send(this, "checkAcceptButton", &[])?;
        Ok(Undefined)
    }

    fn update_reroll_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(outer, &["self", "parent"])?) {
            u.send(
                u.get(outer, "self")?,
                "updateReroll",
                &[u.get(outer, "newModifiers")?],
            )?;
        }
        Ok(Undefined)
    }

    fn update_reroll(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("newModifiers", Value::arg(args, 0)),
            ("self", Null),
        ]);
        u.set(scope, "self", this)?;
        if u.truth(u.send(
            u.class("survarium.item.RerollPreview")?,
            "defer",
            &[
                u.get(this, "_itemId")?,
                u.bind(scope, update_reroll_callback),
            ],
        )?) {
            return Ok(Undefined);
        }
        u.set(this, "_preview", u.get(scope, "newModifiers")?)?;
        u.send(this, "displayOffer", &[u.get(scope, "newModifiers")?])?;
        Ok(Undefined)
    }

    fn display_offer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_modifiers = Value::arg(args, 0);

        u.send(this, "lockWindow", &[Flag(false)])?;
        let selected_modifier = Number(f64::from(
            u.int(u.path(this, &["modifiersList", "selectedIndex"])?) as u32,
        ));
        let modifiers = new_modifiers;
        let modifier_count = Number(f64::from(u.int(u.get(modifiers, "length")?) as u32));
        let icon_container = u.send(
            u.class("survarium.data.IconContainer")?,
            "getInstance",
            &[u.text("modifiers")],
        )?;
        let options = u.list(&[]);
        let mut i = Number(0.0);

        while u.compare(i, modifier_count, Comparison::Less) {
            u.iteration()?;
            u.send(
                options,
                "push",
                &[u.send(
                    u.class("survarium.messages.MessageRerollItem")?,
                    "optionOf",
                    &[u.at(modifiers, i)?, icon_container],
                )?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(this, "showModifierSelection", &[selected_modifier, options])?;
        Ok(Undefined)
    }

    fn update_modifiers_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(outer, &["self", "parent"])?) {
            u.send(
                u.get(outer, "self")?,
                "showModifiers",
                &[u.get(outer, "rerollData")?],
            )?;
        }
        Ok(Undefined)
    }

    fn update_modifiers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("rerollData", Value::arg(args, 0)),
            ("self", Null),
        ]);
        u.set(scope, "self", this)?;
        if u.truth(u.send(
            u.class("survarium.item.RerollPreview")?,
            "defer",
            &[
                u.get(this, "_itemId")?,
                u.bind(scope, update_modifiers_callback),
            ],
        )?) {
            return Ok(Undefined);
        }
        u.send(this, "showModifiers", &[u.get(scope, "rerollData")?])?;
        Ok(Undefined)
    }

    fn show_modifiers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let reroll_data = Value::arg(args, 0);

        let modifier_count: Value;
        let options: Value;
        let icon_container: Value;
        let mut none_rerolled: Value;
        let mut rerolled_index: Value;
        let mut modifier: Value;
        let mut i: Value;
        u.set(this, "_ready", Flag(true))?;
        u.set(this, "_preview", Null)?;
        u.set(this, "closable", Flag(true))?;
        u.send(u.class("survarium.Util")?, "logObject", &[reroll_data])?;
        if !(u.truth(u.path(this, &["rerollContainer", "visible"])?)) {
            u.send(this, "setChooseReollOptionState", &[Flag(false)])?;
        }
        let modifiers = u.cast(u.get(reroll_data, "modifiers")?, u.class("Array")?);
        u.send(this, "lockWindow", &[Flag(false)])?;
        u.set(this, "_rerollCost", u.get(reroll_data, "regular_cost")?)?;
        if u.truth(u.get(this, "_price")?) {
            u.set(u.get(this, "_price")?, "cost", u.get(this, "_rerollCost")?)?;
        }
        if u.truth(modifiers) {
            u.set(
                u.get(this, "_data")?,
                "modifiers",
                u.send(
                    modifiers,
                    "concat",
                    &[if u.truth(u.path(this, &["_data", "modifiersDefault"])?) {
                        u.path(this, &["_data", "modifiersDefault"])?
                    } else {
                        u.list(&[])
                    }],
                )?,
            )?;
            u.set(u.get(this, "_possible")?, "item", u.get(this, "_data")?)?;
            modifier_count = Number(f64::from(u.int(u.get(modifiers, "length")?) as u32));
            options = u.list(&[]);
            icon_container = u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("modifiers")],
            )?;
            none_rerolled = Flag(u.compare(modifier_count, Number(0.0), Comparison::Greater));
            rerolled_index = Number(f64::from(u.int(Number(-1.0))));
            i = Number(0.0);

            while u.compare(i, modifier_count, Comparison::Less) {
                u.iteration()?;
                modifier = u.at(modifiers, i)?;
                if u.truth(u.get(modifier, "was_rerolled_before")?) {
                    none_rerolled = Flag(false);
                    rerolled_index = Number(f64::from(u.int(i)));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            i = Number(0.0);

            while u.compare(i, modifier_count, Comparison::Less) {
                u.iteration()?;
                u.send(
                    options,
                    "push",
                    &[u.send(
                        u.class("survarium.messages.MessageRerollItem")?,
                        "optionOf",
                        &[u.at(modifiers, i)?, icon_container],
                    )?],
                )?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            u.set(
                u.get(this, "modifiersList")?,
                "dataProvider",
                u.construct(u.class("scaleform.clik.data.DataProvider")?, &[options])?,
            )?;
            if (!(u.truth(none_rerolled))) && (!u.equals(rerolled_index, Number(-1.0))) {
                u.set(
                    u.get(this, "modifiersList")?,
                    "selectedIndex",
                    rerolled_index,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn check_accept_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let selected_modifier: Value;
        if u.truth(u.path(this, &["rerollContainer", "visible"])?) {
            selected_modifier = Number(f64::from(
                u.int(u.path(this, &["modifiersList", "selectedIndex"])?),
            ));
            if u.equals(selected_modifier, Number(-1.0)) {
                u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
                return Ok(Undefined);
            }
            u.set(u.get(this, "btnAccept")?, "enabled", {
                let test = u.get(this, "_ready")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.get(this, "_rerollCost")?,
                        u.get(u.class("survarium.controls.PlayerInfo")?, "genericMoney")?,
                        Comparison::LessEqual,
                    ))
                }
            })?;
        } else {
            selected_modifier = Number(f64::from(
                u.int(u.path(this, &["modifiersList2", "selectedIndex"])?),
            ));
            if u.equals(selected_modifier, Number(-1.0)) {
                u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
            } else {
                u.set(u.get(this, "btnAccept")?, "enabled", Flag(true))?;
            }
        }
        Ok(Undefined)
    }

    fn show_modifier_selection(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let options = Value::arg(args, 1);
        u.send(this, "setChooseReollOptionState", &[Flag(true)])?;
        u.send(this, "lockWindow", &[Flag(false)])?;
        u.set(
            u.get(this, "modifiersList2")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[options])?,
        )?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        Ok(Undefined)
    }

    fn option_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let modifier = Value::arg(args, 0);
        let icons = Value::arg(args, 1);
        u.send(
            u.class("survarium.item.ModificationRolls")?,
            "withRange",
            &[
                u.record(&[
                    ("id", u.get(modifier, "id")?),
                    (
                        "icon",
                        u.send(icons, "getIcon", &[u.get(modifier, "icon")?])?,
                    ),
                    ("label", u.get(modifier, "textValue")?),
                    (
                        "propId",
                        if (u.truth(u.get(modifier, "props")?))
                            && (u.truth(u.path(modifier, &["props", "length"])?))
                        {
                            Number(f64::from(u.int(
                                u.get(u.at(u.get(modifier, "props")?, Number(0.0))?, "prop_id")?,
                            ) as u32))
                        } else {
                            Undefined
                        },
                    ),
                ]),
                modifier,
            ],
        )
    }

    fn select_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let index = Number(f64::from(
            u.int(u.path(this, &["modifiersList", "selectedIndex"])?),
        ));
        let options = u.path(this, &["modifiersList", "dataProvider"])?;
        u.send(
            u.get(this, "_possible")?,
            "select",
            &[
                if ((u.truth(options)) && (u.compare(index, Number(0.0), Comparison::GreaterEqual)))
                    && (u.compare(index, u.get(options, "length")?, Comparison::Less))
                {
                    u.get(u.at(options, index)?, "propId")?
                } else {
                    Undefined
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn row_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);

        let mut at = u.cast(target, u.class("DisplayObject")?);

        while (!at.missing())
            && (!(u.is(at, u.class("survarium.buttons.ModificatorListRenderer")?)))
        {
            u.iteration()?;
            at = u.get(at, "parent")?;
        }
        Ok(u.cast(at, u.class("survarium.buttons.ModificatorListRenderer")?))
    }

    fn on_modifier_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let row = u.send(
            u.class("survarium.messages.MessageRerollItem")?,
            "rowOf",
            &[u.get(e, "target")?],
        )?;
        if (!row.missing()) && (!u.get(row, "data")?.missing()) {
            u.send(
                u.get(this, "_possible")?,
                "select",
                &[u.path(row, &["data", "propId"])?],
            )?;
        }
        Ok(Undefined)
    }

    fn on_list_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "selectChanged", &[])?;
        Ok(Undefined)
    }

    fn fit_description(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_stockPanel")?.missing() {
            u.set(
                this,
                "_stockPanel",
                u.send(u.get(this, "rerollContainer")?, "getBounds", &[this])?,
            )?;
            u.set(
                this,
                "_stockPriceY",
                u.path(this, &["checkBoxRegularCost", "y"])?,
            )?;
        }
        let text_height = Number(u.number(u.plus(
            u.path(this, &["decriptionLabel", "textHeight"])?,
            Number(4.0),
        )));
        let panel_height = Number(u.number(u.plus(
            text_height,
            Number(
                (2.0)
                    * (u.number(u.get(
                        u.class("survarium.messages.MessageRerollItem")?,
                        "DESCRIPTION_MARGIN",
                    )?)),
            ),
        )));
        u.set(u.get(this, "rerollContainer")?, "height", panel_height)?;
        {
            let target_obj = u.get(this, "rerollContainer")?;
            u.set(
                target_obj,
                "y",
                u.plus(
                    u.get(target_obj, "y")?,
                    Number(
                        (u.number(u.path(this, &["_stockPanel", "top"])?))
                            - (u.number(u.get(
                                u.send(u.get(this, "rerollContainer")?, "getBounds", &[this])?,
                                "top",
                            )?)),
                    ),
                ),
            )?
        };
        u.set(u.get(this, "decriptionLabel")?, "height", text_height)?;
        u.set(
            u.get(this, "decriptionLabel")?,
            "y",
            u.plus(
                u.path(this, &["_stockPanel", "top"])?,
                u.get(
                    u.class("survarium.messages.MessageRerollItem")?,
                    "DESCRIPTION_MARGIN",
                )?,
            ),
        )?;
        u.set(
            u.get(this, "checkBoxRegularCost")?,
            "y",
            Number(
                (u.number(u.get(this, "_stockPriceY")?))
                    - ((u.number(u.path(this, &["_stockPanel", "height"])?))
                        - (u.number(panel_height))),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_choose_reoll_option_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let choosing = Flag(u.truth(Value::arg(args, 0)));

        u.set(
            u.get(this, "rerollContainer")?,
            "visible",
            Flag(!(u.truth(choosing))),
        )?;
        u.set(u.get(this, "labelChooseModifier2")?, "visible", choosing)?;
        u.set(
            u.get(this, "modifiersList2")?,
            "selectedIndex",
            Number(-1.0),
        )?;
        u.set(u.get(this, "modifiersList2")?, "visible", choosing)?;
        u.set(
            u.get(this, "decriptionLabel")?,
            "visible",
            Flag(!(u.truth(choosing))),
        )?;
        u.set(
            u.get(this, "_price")?,
            "visible",
            Flag(!(u.truth(choosing))),
        )?;
        u.set(
            u.get(this, "modifiersList")?,
            "enabled",
            Flag(!(u.truth(choosing))),
        )?;
        u.set(
            u.get(this, "background")?,
            "height",
            if (!(u.truth(choosing))) && (u.truth(u.get(this, "_price")?)) {
                u.path(this, &["_price", "windowHeight"])?
            } else {
                if !(u.truth(choosing)) {
                    Number(392.0)
                } else {
                    Number(337.0)
                }
            },
        )?;
        u.set(
            u.get(this, "lockBackground")?,
            "height",
            u.path(this, &["background", "height"])?,
        )?;
        let button_area_height = Number(f64::from(u.int(Number(48.0))));
        let background_bottom = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["background", "height"])?)) - (3.0),
        ))));
        u.set(
            u.get(this, "btnAccept")?,
            "y",
            Number(
                (u.number(u.plus(background_bottom, Number(4.0)))) - (u.number(button_area_height)),
            ),
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "y",
            u.path(this, &["btnAccept", "y"])?,
        )?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[if !(u.truth(choosing)) {
                    u.text("btn_reroll_change_label")
                } else {
                    u.text("btn_reroll_choose_label")
                }],
            )?,
        )?;
        u.set(
            u.get(this, "btnClose")?,
            "enabled",
            Flag(!(u.truth(choosing))),
        )?;
        if !(u.truth(choosing)) {
            u.send(
                u.get(this, "_possible")?,
                "show",
                &[
                    u.get(this, "background")?,
                    u.path(this, &["modifiersList", "y"])?,
                ],
            )?;
        }
        u.send(this, "selectChanged", &[])?;
        Ok(Undefined)
    }

    fn lock_window(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let locked = Flag(u.truth(Value::arg(args, 0)));
        u.send(u.get(this, "wheels")?, "playAnimation", &[locked])?;
        u.set(u.get(this, "wheels")?, "visible", locked)?;
        u.set(u.get(this, "lockBackground")?, "visible", locked)?;
        u.set(this, "mouseEnabled", Flag(!(u.truth(locked))))?;
        u.set(this, "mouseChildren", Flag(!(u.truth(locked))))?;
        if u.truth(locked) {
            u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        } else {
            u.send(this, "checkAcceptButton", &[])?;
        }
        Ok(Undefined)
    }

    fn modifier_argument(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let slot = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        if u.equals(id, Number(0.0)) {
            return Ok(Number(f64::from(u.int(slot) as u32)));
        }
        Ok(Number(f64::from(
            u.int(Number(f64::from(-2147483648_i32 | u.int(id)))) as u32,
        )))
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let modifier_index: Value;
        let old: Value;
        let formatter: Value;
        let mut offered: Value;
        let cursor: Value;
        if !(u.truth(u.path(this, &["btnAccept", "enabled"])?)) {
            return Ok(Undefined);
        }
        let selected_modifier = Number(f64::from(
            u.int(u.path(this, &["modifiersList", "selectedIndex"])?) as u32,
        ));
        if u.truth(u.path(this, &["rerollContainer", "visible"])?) {
            modifier_index = Number(f64::from(u.int(selected_modifier) as u32));
            old = Number(f64::from(u.int(u.get(
                u.at(
                    u.path(this, &["modifiersList", "dataProvider"])?,
                    modifier_index,
                )?,
                "id",
            )?) as u32));
            u.set(
                this,
                "_preview",
                u.send(
                    u.class("survarium.item.RerollPreview")?,
                    "reroll",
                    &[u.get(this, "_data")?, old],
                )?,
            )?;
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "itemCall",
                &[
                    u.text("reroll_item_modifier"),
                    u.get(this, "_itemId")?,
                    u.send(
                        u.class("survarium.messages.MessageRerollItem")?,
                        "modifierArgument",
                        &[old, modifier_index],
                    )?,
                    Number(0.0),
                ],
            )?;
            u.set(this, "closable", Flag(false))?;
            if u.truth(u.get(this, "_preview")?) {
                formatter = u.construct(u.class("survarium.item.ItemFactory")?, &[])?;
                {
                    let iteration_values = u.get(this, "_preview")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        offered = u.at(iteration_values, key_of)?;
                        u.send(formatter, "fillModifierDescription", &[offered])?;
                    }
                }
                cursor = u.send(
                    u.class("survarium.item.RerollPreview")?,
                    "state",
                    &[u.get(this, "_itemId")?],
                )?;
                u.set(cursor, "choices", u.get(this, "_preview")?)?;
                u.set(cursor, "index", modifier_index)?;
                u.send(
                    u.class("survarium.item.RerollPreview")?,
                    "sent",
                    &[u.get(this, "_itemId")?, u.get(this, "_rerollCost")?],
                )?;
                u.send(this, "displayOffer", &[u.get(this, "_preview")?])?;
            } else {
                u.set(this, "_ready", Flag(false))?;
                u.send(this, "checkAcceptButton", &[])?;
            }
        } else {
            u.send(
                this,
                "choose",
                &[u.path(this, &["modifiersList2", "selectedIndex"])?],
            )?;
        }
        Ok(Undefined)
    }

    fn choose(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut m: Value;
        let slot = Number(f64::from(
            u.int(u.path(this, &["modifiersList", "selectedIndex"])?),
        ));
        if (u.compare(slot, Number(0.0), Comparison::Less))
            || (!(u.truth(u.get(this, "_preview")?)))
        {
            return Ok(Undefined);
        }
        let old = Number(f64::from(u.int(u.get(
            u.at(u.path(this, &["modifiersList", "dataProvider"])?, slot)?,
            "id",
        )?) as u32));
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "itemCall",
            &[
                u.text("modifier_choosed"),
                u.get(this, "_itemId")?,
                u.send(
                    u.class("survarium.messages.MessageRerollItem")?,
                    "modifierArgument",
                    &[old, slot],
                )?,
                Number(f64::from(u.int(index) as u32)),
            ],
        )?;
        let cursor = u.send(
            u.class("survarium.item.RerollPreview")?,
            "state",
            &[u.get(this, "_itemId")?],
        )?;
        if (!(u.truth(cursor))) || (!(u.truth(old))) {
            u.set(this, "_preview", Null)?;
            u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
            return Ok(Undefined);
        }
        let mods = u.list(&[]);
        {
            let iteration_values = u.path(this, &["_data", "modifiers"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                m = u.at(iteration_values, key_of)?;
                if u.truth(u.get(m, "isDefault")?) {
                    continue;
                }
                u.send(
                    mods,
                    "push",
                    &[
                        if (u.equals(u.get(m, "id")?, old)) && (!u.equals(index, Number(3.0))) {
                            u.at(u.get(this, "_preview")?, index)?
                        } else {
                            m
                        },
                    ],
                )?;
            }
        }
        u.set(cursor, "paid", Flag(false))?;
        u.set(cursor, "choices", Null)?;
        u.set(cursor, "mods", mods)?;
        u.send(
            u.class("survarium.item.RerollPreview")?,
            "sent",
            &[u.get(this, "_itemId")?, Number(0.0)],
        )?;
        u.send(
            this,
            "showModifiers",
            &[u.record(&[
                ("regular_cost", u.get(this, "_rerollCost")?),
                ("modifiers", mods),
            ])],
        )?;
        u.set(u.get(this, "modifiersList")?, "selectedIndex", slot)?;
        u.send(this, "checkAcceptButton", &[])?;
        Ok(Undefined)
    }

    fn on_message_cancel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);
        if u.truth(u.path(this, &["rerollContainer", "visible"])?) {
            u.base_send(
                this,
                "survarium.messages.MessageAccept",
                "onMessageCancel",
                &[event],
            )?;
            return Ok(Undefined);
        }
        if ((event.missing())
            || (!u.equals(u.get(event, "currentTarget")?, u.get(this, "btnCancel")?)))
            || (u.compare(
                u.path(this, &["modifiersList", "selectedIndex"])?,
                Number(0.0),
                Comparison::Less,
            ))
        {
            return Ok(Undefined);
        }
        u.send(this, "choose", &[Number(3.0)])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SHOW_CARD", u.text("rerollShowCard"))?;
        u.set(this, "HIDE_CARD", u.text("rerollHideCard"))?;
        u.set(this, "DESCRIPTION_MARGIN", Number(10.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.messages.MessageAccept", &[])?;
        Ok(Undefined)
    }
}
