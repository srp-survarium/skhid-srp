use super::*;

pub const BACKGROUND_EULA: Panel = Panel {
    name: "BackgroundEULA",
    base: "MovieClip",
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

pub mod enter_text_area {
    use super::*;
    pub const ENTER_TEXT_AREA: Panel = Panel {
        name: "EnterTextArea",
        base: "survarium.controls.SrvTextInput",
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
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod eula_text_area {
    use super::*;
    pub const EULA_TEXT_AREA: Panel = Panel {
        name: "EulaTextArea",
        base: "scaleform.clik.controls.TextArea",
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
        u.base_init(this, "scaleform.clik.controls.TextArea", &[])?;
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

pub mod login_background {
    use super::*;
    pub const LOGIN_BACKGROUND: Panel = Panel {
        name: "LoginBackground",
        base: "BitmapData",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bitmap_width = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(2090.0))),
        ));
        let bitmap_height = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(1080.0))),
        ));
        u.base_init(this, "BitmapData", &[bitmap_width, bitmap_height])?;
        Ok(Undefined)
    }
}

pub mod login_menu {
    use super::*;
    pub const LOGIN_MENU: Panel = Panel {
        name: "LoginMenu",
        base: "MovieClip",
        interfaces: &[],
        shared: &[Field("scaleFactor", Kind::Number)],
        instance: &[
            Field("status", Kind::Reference),
            Field("status_str", Kind::Reference),
            Field("registration_str", Kind::Reference),
            Field("login_input", Kind::Reference),
            Field("password_input", Kind::Reference),
            Field("sign_in_btn", Kind::Reference),
            Field("register_btn", Kind::Reference),
            Field("exit_btn", Kind::Reference),
            Field("save_checkbox", Kind::Reference),
            Field("loadingIndicator", Kind::Reference),
            Field("panelContainer", Kind::Reference),
            Field("tweenLite", Kind::Reference),
            Field("_layout", Kind::Reference),
            Field("_superHeight", Kind::Uint),
            Field("_superWidth", Kind::Uint),
            Field("_back", Kind::Reference),
            Method("onLocal", on_local),
            Method("set_status", set_status),
            Method("onTextUpdated", on_text_updated),
            Method("show_eula_wnd", show_eula_wnd),
            Method("set_localization_data", set_localization_data),
            Method("onChangeCursor", on_change_cursor),
            Method("onRegistrationClicked", on_registration_clicked),
            Method("configUI", config_ui),
            Method("callSignIn", call_sign_in),
            Method("onStageResize", on_stage_resize),
            Method("onBtnUpdate", on_btn_update),
            Method("agree_eula", agree_eula),
            Method("disagree_eula", disagree_eula),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn on_local(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(
            u.get(this, "sign_in_btn")?,
            "label",
            u.send(value, "toUpperCase", &[])?,
        )?;
        Ok(Undefined)
    }

    fn set_status(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "status")?, "text", value)?;
        u.send(this, "onTextUpdated", &[])?;
        Ok(Undefined)
    }

    fn on_text_updated(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "loadingIndicator")?,
            "x",
            u.plus(
                Number(
                    (u.number(u.plus(
                        u.path(this, &["status_str", "x"])?,
                        u.get(
                            u.send(u.get(this, "status_str")?, "getLineMetrics", &[Number(0.0)])?,
                            "x",
                        )?,
                    ))) - (u.number(u.path(this, &["loadingIndicator", "width"])?)),
                ),
                Number(5.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn show_eula_wnd(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[
                u.text("eula"),
                u.record(&[
                    (
                        "label_window",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("EULA_label")],
                        )?,
                    ),
                    (
                        "text",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("EULA")],
                        )?,
                    ),
                    ("onYes", u.get(this, "agree_eula")?),
                    ("onNo", u.get(this, "disagree_eula")?),
                    (
                        "label_ok",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("accept")],
                        )?,
                    ),
                    (
                        "label_ok",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("label_cancel")],
                        )?,
                    ),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn set_localization_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "setData",
            &[value],
        )?;
        u.set(
            u.get(this, "login_input")?,
            "defaultText",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("login_default_text")],
            )?,
        )?;
        u.set(
            u.get(this, "password_input")?,
            "defaultText",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("password_default_text")],
            )?,
        )?;
        u.send(u.class("SrpLoginHint")?, "apply", &[this])?;
        Ok(Undefined)
    }

    fn on_change_cursor(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        let v_new: Value = if u.equals(u.get(e, "cursor")?, u.text("ibeam")) {
            Number(f64::from(u.int(Number(6.0)) as u32))
        } else if !u.equals(u.get(e, "cursor")?, u.text("arrow")) {
            Number(f64::from(u.int(Number(2.0)) as u32))
        } else {
            Number(f64::from(u.int(Number(1.0)) as u32))
        };
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("set_mouse_cursor"), v_new],
        )?;
        Ok(Undefined)
    }

    fn on_registration_clicked(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "configUI")?,
            ],
        )?;
        u.set(
            this,
            "tweenLite",
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    u.get(this, "panelContainer")?,
                    Number(0.8),
                    u.record(&[("delay", Number(0.5)), ("alpha", Number(1.0))]),
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn call_sign_in(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("sign_in_button_clicked"),
                u.path(this, &["login_input", "text"])?,
                u.path(this, &["password_input", "text"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_stage_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            Number(
                (u.number(u.path(this, &["stage", "stageWidth"])?))
                    / (u.number(u.path(this, &["stage", "stageHeight"])?)),
            ),
            Number(1.85),
            Comparison::Less,
        ) {
            u.set(
                u.class("LoginMenu")?,
                "scaleFactor",
                Number(
                    (u.number(u.path(this, &["stage", "stageWidth"])?))
                        / (u.number(u.get(this, "_superWidth")?)),
                ),
            )?;
        } else {
            u.set(
                u.class("LoginMenu")?,
                "scaleFactor",
                Number(
                    (u.number(u.path(this, &["stage", "stageHeight"])?))
                        / (u.number(u.get(this, "_superHeight")?)),
                ),
            )?;
        }
        u.set(
            u.class("LoginMenu")?,
            "scaleFactor",
            Number(
                (f64::from(u.int(Number(
                    ((u.number(u.path(this, &["stage", "stageHeight"])?))
                        / (u.number(u.get(this, "_superHeight")?)))
                        / (0.01),
                )))) * (0.01),
            ),
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "setScaleFactor",
            &[u.get(u.class("LoginMenu")?, "scaleFactor")?],
        )?;
        u.set(this, "scaleX", u.get(u.class("LoginMenu")?, "scaleFactor")?)?;
        u.set(this, "scaleY", u.get(u.class("LoginMenu")?, "scaleFactor")?)?;
        let cover = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                Number(
                    ((u.number(u.path(this, &["stage", "stageWidth"])?))
                        / (u.number(u.get(u.class("LoginMenu")?, "scaleFactor")?)))
                        / (u.number(u.path(this, &["_back", "bitmapData", "width"])?)),
                ),
                Number(
                    ((u.number(u.path(this, &["stage", "stageHeight"])?))
                        / (u.number(u.get(u.class("LoginMenu")?, "scaleFactor")?)))
                        / (u.number(u.path(this, &["_back", "bitmapData", "height"])?)),
                ),
            ],
        )?));
        u.set(
            u.get(this, "_back")?,
            "smoothing",
            Flag(u.compare(cover, Number(1.0), Comparison::Greater)),
        )?;
        u.set(
            u.get(this, "_back")?,
            "scaleX",
            u.set(u.get(this, "_back")?, "scaleY", cover)?,
        )?;
        u.send(
            u.get(this, "_layout")?,
            "setScaleFactor",
            &[u.get(u.class("LoginMenu")?, "scaleFactor")?],
        )?;
        u.send(u.get(this, "_layout")?, "reflow", &[])?;
        u.set(
            u.get(this, "panelContainer")?,
            "x",
            Number(f64::from(u.int(u.path(this, &["panelContainer", "x"])?))),
        )?;
        Ok(Undefined)
    }

    fn on_btn_update(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(this, &["sign_in_btn", "enabled"])?) {
            u.send(
                u.get(this, "sign_in_btn")?,
                "removeEventListener",
                &[u.text("stateChange"), u.get(this, "onBtnUpdate")?],
            )?;
            u.send(
                u.get(this, "loadingIndicator")?,
                "gotoAndStop",
                &[Number(1.0)],
            )?;
        }
        Ok(Undefined)
    }

    fn agree_eula(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("eula_agree_button_clicked"),
                u.path(this, &["login_input", "text"])?,
                u.path(this, &["password_input", "text"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn disagree_eula(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("eula_not_agree_button_clicked")],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "scaleFactor", Number(1.0))?;
        Ok(Undefined)
    }

    fn build_callback(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "moveFocus",
            &[u.text("tab")],
        )?;
        Ok(Undefined)
    }

    fn build_callback_2(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.path(outer, &["$this", "loadingIndicator"])?,
            "gotoAndPlay",
            &[Number(1.0)],
        )?;
        u.send(
            u.path(outer, &["$this", "sign_in_btn"])?,
            "addEventListener",
            &[
                u.text("stateChange"),
                u.path(outer, &["$this", "onBtnUpdate"])?,
            ],
        )?;
        u.send(u.get(outer, "$this")?, "callSignIn", &[])?;
        u.set(u.path(outer, &["$this", "status"])?, "alpha", Number(1.0))?;
        Ok(Undefined)
    }

    fn build_callback_3(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.equals(u.get(e, "keyCode")?, u.get(u.class("Keyboard")?, "ESCAPE")?) {
            if !u.equals(
                u.send(u.class("survarium.controls.Message")?, "isAnyMessage", &[])?,
                Number(-1.0),
            ) {
                u.send(
                    u.class("survarium.controls.Message")?,
                    "close",
                    &[u.send(u.class("survarium.controls.Message")?, "isAnyMessage", &[])?],
                )?;
            } else {
                u.send(outer, "exit_button_clicked", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn build_callback_4(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[
                u.text("ask"),
                u.record(&[
                    (
                        "text",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("exit_game_confirm_text")],
                        )?,
                    ),
                    ("onYes", u.get(outer, "callExit")?),
                    (
                        "label_ok",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("exit_game_confirm_accept")],
                        )?,
                    ),
                    (
                        "label_cancel",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("exit_game_confirm_cancel")],
                        )?,
                    ),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn build_callback_5(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("exit_button_clicked")],
        )?;
        Ok(Undefined)
    }

    fn build_callback_6(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.send(e, "preventDefault", &[])?;
        if (u.equals(u.get(e, "keyCode")?, u.get(u.class("Keyboard")?, "ENTER")?))
            && (u.truth(u.path(outer, &["$this", "sign_in_btn", "enabled"])?))
        {
            u.send(outer, "sign_in_button_clicked", &[Null])?;
        }
        Ok(Undefined)
    }

    fn build_callback_7(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.set(
            u.path(outer, &["$this", "password_input"])?,
            "text",
            u.text(""),
        )?;
        Ok(Undefined)
    }

    fn build_callback_8(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let tx = u.cast(
            u.get(e, "currentTarget")?,
            u.class("scaleform.clik.controls.TextInput")?,
        );
        if u.truth(u.get(tx, "focused")?) {
            u.send(
                u.get(tx, "textField")?,
                "setSelection",
                &[Number(0.0), u.get(tx, "length")?],
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("sign_in_button_clicked", Null),
            ("exit_button_clicked", Null),
            ("callExit", Null),
        ]);

        u.set(
            this,
            "loadingIndicator",
            u.construct(u.class("LoadingIndicator")?, &[])?,
        )?;
        u.set(
            this,
            "panelContainer",
            u.construct(u.class("PanelContainer")?, &[])?,
        )?;
        u.set(this, "_superHeight", Number(1080.0))?;
        u.set(this, "_superWidth", Number(1920.0))?;
        u.base_init(this, "MovieClip", &[])?;
        let update_focus = u.bind(scope, build_callback);
        u.set(
            scope,
            "sign_in_button_clicked",
            u.bind(scope, build_callback_2),
        )?;
        let on_key_down_k = u.bind(scope, build_callback_3);
        u.set(
            scope,
            "exit_button_clicked",
            u.bind(scope, build_callback_4),
        )?;
        u.set(scope, "callExit", u.bind(scope, build_callback_5))?;
        let try_enter_pass = u.bind(scope, build_callback_6);
        let clear_pass = u.bind(scope, build_callback_7);
        let select_all = u.bind(scope, build_callback_8);
        _ = u.construct(
            u.class("TextFormat")?,
            &[
                u.text("Calibri"),
                Number(18.0),
                Number(16777215.0),
                Flag(true),
            ],
        )?;
        _ = u.construct(
            u.class("TextFormat")?,
            &[
                u.text("Calibri"),
                Number(18.0),
                Number(16777215.0),
                Flag(true),
            ],
        )?;
        let sprite_mail = u.path(this, &["panelContainer", "spriteMail"])?;
        let sprite_pass = u.path(this, &["panelContainer", "spritePass"])?;
        u.set(
            this,
            "loadingIndicator",
            u.path(this, &["panelContainer", "loadingIndicator"])?,
        )?;
        u.set(
            sprite_mail,
            "mouseEnabled",
            u.set(sprite_pass, "mouseEnabled", Flag(false))?,
        )?;
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        let back_container = u.construct(u.class("MovieClip")?, &[])?;
        u.send(this, "addChild", &[back_container])?;
        u.set(
            this,
            "_back",
            u.construct(
                u.class("Bitmap")?,
                &[u.construct(u.class("LoginBackground")?, &[])?],
            )?,
        )?;
        u.send(back_container, "addChild", &[u.get(this, "_back")?])?;
        u.set(
            this,
            "exit_btn",
            u.construct(u.class("ButtonCloseWindow2")?, &[])?,
        )?;
        u.set(u.get(this, "exit_btn")?, "focusable", Flag(false))?;
        u.set(u.get(this, "panelContainer")?, "alpha", Number(0.0))?;
        u.send(this, "addChild", &[u.get(this, "panelContainer")?])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "configUI")?,
            ],
        )?;
        _ = Number(f64::from(u.int(Number(20.0)) as u32));
        u.set(
            this,
            "save_checkbox",
            u.path(this, &["panelContainer", "save_checkbox"])?,
        )?;
        u.set(
            this,
            "sign_in_btn",
            u.path(this, &["panelContainer", "sign_in_btn"])?,
        )?;
        u.set(
            this,
            "login_input",
            u.path(this, &["panelContainer", "login_input"])?,
        )?;
        u.set(u.get(this, "login_input")?, "maxChars", Number(120.0))?;
        u.set(
            this,
            "password_input",
            u.path(this, &["panelContainer", "password_input"])?,
        )?;
        u.set(u.get(this, "password_input")?, "maxChars", Number(120.0))?;
        u.set(
            u.get(this, "password_input")?,
            "displayAsPassword",
            Flag(true),
        )?;
        u.set(
            this,
            "status_str",
            u.path(this, &["panelContainer", "status"])?,
        )?;
        u.set(this, "status", u.path(this, &["panelContainer", "status"])?)?;
        u.set(u.get(this, "status")?, "alpha", Number(0.2))?;
        u.set(
            this,
            "register_btn",
            u.path(this, &["panelContainer", "register_btn"])?,
        )?;
        u.send(
            u.get(this, "register_btn")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onRegistrationClicked")?],
        )?;
        u.set(u.get(this, "status_str")?, "autoSize", u.text("center"))?;
        u.set(u.get(this, "loadingIndicator")?, "alpha", Number(0.7))?;
        let spr = u.construct(u.class("MovieClip")?, &[])?;
        u.send(u.get(this, "stage")?, "addChild", &[spr])?;
        u.send(
            u.class("survarium.controls.Message")?,
            "initStage",
            &[u.cast(spr, u.class("Sprite")?)],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "registerBackground",
            &[u.class("BackBlack")?],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "registerMessage",
            &[u.text("ask"), u.class("survarium.messages.MessageApply")?],
        )?;
        u.send(
            u.class("survarium.controls.Message")?,
            "registerMessage",
            &[u.text("eula"), u.class("survarium.messages.MessageEULA")?],
        )?;
        u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "setModalClip",
            &[this],
        )?;
        u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "moveFocus",
            &[u.text("tab")],
        )?;
        u.builtin(Builtin::Timeout, &[update_focus, Number(10.0)])?;
        u.send(u.get(this, "login_input")?, "invalidate", &[u.text("all")])?;
        u.send(
            u.get(this, "sign_in_btn")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(scope, "sign_in_button_clicked")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?, on_key_down_k],
        )?;
        u.send(
            u.get(this, "exit_btn")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(scope, "exit_button_clicked")?],
        )?;
        u.send(
            u.get(this, "login_input")?,
            "addEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
                try_enter_pass,
            ],
        )?;
        u.send(
            u.get(this, "password_input")?,
            "addEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
                try_enter_pass,
            ],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "onLocal")?, u.text("login_label")],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "exit_btn")?, u.text("exit")],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "register_btn")?, u.text("registration_str")],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "save_checkbox")?, u.text("save_password_str")],
        )?;
        u.set(
            spr,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(u.get(spr, "layoutData")?, "alignV", u.text("top"))?;
        u.set(u.get(spr, "layoutData")?, "alignH", u.text("left"))?;
        u.set(u.get(spr, "layoutData")?, "offsetV", Number(0.0))?;
        u.set(u.get(spr, "layoutData")?, "offsetH", Number(0.0))?;
        u.set(
            u.get(this, "exit_btn")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["exit_btn", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["exit_btn", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["exit_btn", "layoutData"])?,
            "offsetV",
            Number(20.0),
        )?;
        u.set(
            u.path(this, &["exit_btn", "layoutData"])?,
            "offsetH",
            Number(-20.0),
        )?;
        u.set(
            u.get(this, "panelContainer")?,
            "layoutData",
            u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
        )?;
        u.set(
            u.path(this, &["panelContainer", "layoutData"])?,
            "alignV",
            u.text("top"),
        )?;
        u.set(
            u.path(this, &["panelContainer", "layoutData"])?,
            "alignH",
            u.text("right"),
        )?;
        u.set(
            u.path(this, &["panelContainer", "layoutData"])?,
            "offsetV",
            Number(-0.0),
        )?;
        u.set(
            u.path(this, &["panelContainer", "layoutData"])?,
            "offsetH",
            Number(-40.0),
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onStageResize")?,
            ],
        )?;
        u.set(
            this,
            "_layout",
            u.construct(u.class("scaleform.clik.layout.Layout")?, &[])?,
        )?;
        u.set(u.get(this, "_layout")?, "tiedToStageSize", Flag(true))?;
        u.send(this, "addChild", &[u.get(this, "_layout")?])?;
        u.send(u.get(this, "_layout")?, "reflow", &[])?;
        u.set(
            u.get(this, "panelContainer")?,
            "x",
            Number(
                (((u.number(u.get(back_container, "width")?)) - (170.0))
                    - (u.number(u.path(this, &["panelContainer", "width"])?)))
                    - (40.0),
            ),
        )?;
        u.send(
            u.path(this, &["login_input", "textField"])?,
            "addEventListener",
            &[u.get(u.class("Event")?, "CHANGE")?, clear_pass],
        )?;
        u.send(
            u.get(this, "login_input")?,
            "addEventListener",
            &[u.text("stateChange"), select_all],
        )?;
        u.send(
            u.get(this, "password_input")?,
            "addEventListener",
            &[u.text("stateChange"), select_all],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[u.text("mouseCursorChange"), u.get(this, "onChangeCursor")?],
        )?;
        u.send(u.class("SrpLoginHint")?, "apply", &[this])?;
        Ok(Undefined)
    }
}

pub const PANEL_CONTAINER: Panel = Panel {
    name: "PanelContainer",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[
        Field("status", Kind::Reference),
        Field("login_input", Kind::Reference),
        Field("spritePass", Kind::Reference),
        Field("sign_in_btn", Kind::Reference),
        Field("save_checkbox", Kind::Reference),
        Field("password_input", Kind::Reference),
        Field("spriteMail", Kind::Reference),
        Field("loadingIndicator", Kind::Reference),
        Field("register_btn", Kind::Reference),
    ],
    start: None,
    create: None,
};

pub mod sprite_mail {
    use super::*;
    pub const SPRITE_MAIL: Panel = Panel {
        name: "SpriteMail",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;

        while u.compare(
            u.get(this, "numChildren")?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(this, "removeChildAt", &[Number(0.0)])?;
        }
        let g = u.get(this, "graphics")?;
        u.send(g, "beginFill", &[Number(16777215.0), Number(0.5)])?;
        u.send(g, "drawCircle", &[Number(9.0), Number(3.0), Number(4.0)])?;
        u.send(g, "drawCircle", &[Number(9.0), Number(3.0), Number(3.0)])?;
        u.send(g, "moveTo", &[Number(2.0), Number(14.0)])?;
        u.send(
            g,
            "curveTo",
            &[Number(2.0), Number(9.0), Number(9.0), Number(9.0)],
        )?;
        u.send(
            g,
            "curveTo",
            &[Number(16.0), Number(9.0), Number(16.0), Number(14.0)],
        )?;
        u.send(g, "lineTo", &[Number(2.0), Number(14.0)])?;
        u.send(g, "moveTo", &[Number(3.0), Number(13.0)])?;
        u.send(
            g,
            "curveTo",
            &[Number(3.0), Number(10.0), Number(9.0), Number(10.0)],
        )?;
        u.send(
            g,
            "curveTo",
            &[Number(15.0), Number(10.0), Number(15.0), Number(13.0)],
        )?;
        u.send(g, "lineTo", &[Number(3.0), Number(13.0)])?;
        u.send(g, "endFill", &[])?;
        Ok(Undefined)
    }
}

pub const SPRITE_PASS: Panel = Panel {
    name: "SpritePass",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod srp_login_hint {
    use super::*;
    pub const SRP_LOGIN_HINT: Panel = Panel {
        name: "SrpLoginHint",
        base: "Object",
        interfaces: &[],
        shared: &[Method("apply", apply)],
        instance: &[],
        start: None,
        create: None,
    };

    fn apply(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let menu = Value::arg(args, 0);

        u.set(u.get(menu, "register_btn")?, "visible", Flag(false))?;
        u.set(u.get(menu, "register_btn")?, "enabled", Flag(false))?;
        u.set(u.get(menu, "register_btn")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(menu, "register_btn")?, "mouseChildren", Flag(false))?;
        u.set(u.get(menu, "register_btn")?, "tabEnabled", Flag(false))?;
        let mut hint = u.get(menu, "registration_str")?;
        if hint.missing() {
            hint = u.construct(u.class("TextField")?, &[])?;
            u.set(menu, "registration_str", hint)?;
            u.set(hint, "x", u.path(menu, &["login_input", "x"])?)?;
            u.set(hint, "y", u.path(menu, &["register_btn", "y"])?)?;
            u.set(hint, "width", u.path(menu, &["login_input", "width"])?)?;
            u.set(hint, "height", Number(56.0))?;
            u.set(hint, "wordWrap", Flag(true))?;
            u.set(hint, "multiline", Flag(true))?;
            u.set(hint, "selectable", Flag(false))?;
            u.set(hint, "mouseEnabled", Flag(false))?;
            u.set(hint, "tabEnabled", Flag(false))?;
            u.set(
                hint,
                "defaultTextFormat",
                u.construct(
                    u.class("TextFormat")?,
                    &[
                        u.text("Calibri"),
                        Number(18.0),
                        Number(16777215.0),
                        Flag(false),
                        Flag(false),
                        Flag(false),
                        Null,
                        Null,
                        u.text("center"),
                    ],
                )?,
            )?;
            u.send(u.get(menu, "panelContainer")?, "addChild", &[hint])?;
        }
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[hint, u.text("st_srp_login_account_hint")],
        )?;
        Ok(Undefined)
    }
}

pub mod sv_button1_focused {
    use super::*;
    pub const SV_BUTTON1_FOCUSED: Panel = Panel {
        name: "SvButton1Focused",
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

pub mod sv_button_empty_back {
    use super::*;
    pub const SV_BUTTON_EMPTY_BACK: Panel = Panel {
        name: "SvButtonEmptyBack",
        base: "survarium.buttons.ButtonLink",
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
        u.base_init(this, "survarium.buttons.ButtonLink", &[])?;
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
