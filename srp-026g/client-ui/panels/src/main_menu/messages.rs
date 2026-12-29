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

pub mod message_apply_settings {
    use super::*;
    pub const MESSAGE_APPLY_SETTINGS: Panel = Panel {
        name: "survarium.messages.MessageApplySettings",
        base: "survarium.messages.MessageApply",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: None,
    };

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.messages.MessageApply",
            "onMessageCancel",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("cancel_changes"),
                    u.path(this, &["_data", "selectedIndex"])?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_data")?) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("accept_changes"),
                    u.path(this, &["_data", "selectedIndex"])?,
                ],
            )?;
        }
        u.base_send(
            this,
            "survarium.messages.MessageApply",
            "onMessageAccept",
            &[],
        )?;
        Ok(Undefined)
    }
}

pub mod message_enter_promo {
    use super::*;
    pub const MESSAGE_ENTER_PROMO: Panel = Panel {
        name: "survarium.messages.MessageEnterPromo",
        base: "survarium.messages.MessageBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnAccept", Kind::Reference),
            Field("textInput", Kind::Reference),
            Field("loadingIndicator", Kind::Reference),
            Field("warning", Kind::Reference),
            Field("_lastPromo", Kind::String),
            Field("MIN_CHARS", Kind::Int),
            Field("MAX_CHARS", Kind::Int),
            Method("handleInput", handle_input),
            Method("close", close),
            Method("configUI", config_ui),
            Method("requestKeyValidation", request_key_validation),
            Method("updatePromo", update_promo),
            Method("checkLocalKeyValidation", check_local_key_validation),
            Method("handleCodeValidation", handle_code_validation),
            Method("onMessageCancel", on_message_cancel),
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
            } else if case_value == u.get(u.class("Keyboard")?, "ESCAPE")? {
                1
            } else if case_value == u.get(u.class("Keyboard")?, "BACKSPACE")? {
                2
            } else {
                3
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
                    && u.is(u.path(this, &["stage", "focus"])?, u.class("TextField")?)
                {
                    u.set(u.get(this, "stage")?, "focus", this)?;
                }
                break 'choice1;
            }
            if choice <= 2 {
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
            u.get(this, "btnAccept")?,
            "label",
            u.path(this, &["_data", "label_ok"])?,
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
            u.path(this, &["_data", "default_text"])?,
        )?;
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "loadingIndicator")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn request_key_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "btnAccept")?, "enabled", Flag(false))?;
        u.set(u.get(this, "textInput")?, "enabled", Flag(false))?;
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndPlay",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "loadingIndicator")?, "visible", Flag(false))?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("request_promo_key_validation"),
                u.path(this, &["textInput", "text"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn update_promo(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let promo = u.coerce(u.path(this, &["textInput", "text"])?, Kind::String);
        u.set(this, "_lastPromo", promo)?;
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "loadingIndicator")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "btnAccept")?,
            "enabled",
            u.send(this, "checkLocalKeyValidation", &[])?,
        )?;
        Ok(Undefined)
    }

    fn check_local_key_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.compare(
                u.path(this, &["_lastPromo", "length"])?,
                u.get(this, "MIN_CHARS")?,
                Comparison::GreaterEqual,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.path(this, &["_lastPromo", "length"])?,
                    u.get(this, "MAX_CHARS")?,
                    Comparison::LessEqual,
                ))
            }
        })))
    }

    fn handle_code_validation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let is_valid = Flag(u.truth(Value::arg(args, 0)));
        let warning_text = u.coerce(args.get(1).copied().unwrap_or(Null), Kind::String);
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.set(u.get(this, "loadingIndicator")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "btnAccept")?,
            "enabled",
            u.send(this, "checkLocalKeyValidation", &[])?,
        )?;
        u.set(u.get(this, "textInput")?, "enabled", Flag(true))?;
        if u.equals(is_valid, Flag(false)) {
            u.send(u.get(this, "warning")?, "showWarning", &[warning_text])?;
            u.set(u.get(this, "warning")?, "visible", Flag(true))?;
        } else {
            u.send(
                u.class("survarium.controls.Message")?,
                "onClick",
                &[u.get(this, "_id")?, u.text("yes"), u.get(this, "_data")?],
            )?;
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
        u.set(this, "MAX_CHARS", Number(20.0))?;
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
        u.set(u.get(this, "warning")?, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod message_press_keybind {
    use super::*;
    pub const MESSAGE_PRESS_KEYBIND: Panel = Panel {
        name: "survarium.messages.MessagePressKeybind",
        base: "survarium.messages.MessageBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldAction", Kind::Reference),
            Field("textField", Kind::Reference),
            Field("Icon", Kind::Reference),
            Method("cleanUp", clean_up),
            Method("configUI", config_ui),
        ],
        start: None,
        create: Some(build),
    };

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageBase", "cleanUp", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageBase", "configUI", &[])?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "textLabel"])?,
            )?;
            u.set(
                u.get(this, "textFieldAction")?,
                "text",
                u.path(this, &["_data", "textActionLabel"])?,
            )?;
            u.set(
                u.get(this, "Icon")?,
                "x",
                Number(
                    ((u.number(u.plus(
                        u.path(this, &["textFieldAction", "x"])?,
                        u.get(
                            u.send(
                                u.get(this, "textFieldAction")?,
                                "getLineMetrics",
                                &[Number(0.0)],
                            )?,
                            "x",
                        )?,
                    ))) - (u.number(u.path(this, &["Icon", "width"])?)))
                        - (7.0),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.messages.MessageBase", &[])?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(13.0)],
        )?;
        Ok(Undefined)
    }
}

pub mod message_reassign {
    use super::*;
    pub const MESSAGE_REASSIGN: Panel = Panel {
        name: "survarium.messages.MessageReassign",
        base: "survarium.messages.MessageApply",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("onMessageCancel", on_message_cancel),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: None,
    };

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
            &[u.text("reassign_cancel_clicked")],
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
            &[u.text("reassign_ok_clicked")],
        )?;
        Ok(Undefined)
    }
}
