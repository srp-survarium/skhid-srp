use super::*;

pub mod action_menu {
    use super::*;
    pub const ACTION_MENU: Panel = Panel {
        name: "survarium.menu.ActionMenu",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("background", Kind::Reference),
            Field("menu_buttons", Kind::Reference),
            Field("btnPromo", Kind::Reference),
            Field("label", Kind::Reference),
            Field("tiledSprite", Kind::Any),
            Field("_actions", Kind::Reference),
            Field("_current_action", Kind::String),
            Field("_promoMessage", Kind::Reference),
            Method("setData", set_data),
            Method("simButton", sim_button),
            Method("configUI", config_ui),
            Method("handlePromoKeyValidation", handle_promo_key_validation),
            Method("showPromo", show_promo),
            Method("onClose", on_close),
            Method("takeAction", take_action),
            Method("exitBattle", exit_battle),
            Method("closeMe", close_me),
            Method("showSettings", show_settings),
            Method("logout", logout),
            Method("exitGame", exit_game),
            Method("action_accept", action_accept),
        ],
        start: None,
        create: Some(build),
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let buttons = Value::arg(args, 0);
        let promo_enabled = Flag(u.truth(Value::arg(args, 1)));

        u.set(
            u.get(this, "menu_buttons")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[buttons])?,
        )?;
        let buttons_height = Number(f64::from(
            u.int(Number((u.number(u.get(buttons, "length")?)) * (37.0))) as u32,
        ));
        u.set(u.get(this, "menu_buttons")?, "height", buttons_height)?;
        if u.truth(promo_enabled) {
            u.set(u.get(this, "btnPromo")?, "visible", Flag(true))?;
            u.set(
                u.get(this, "btnPromo")?,
                "y",
                u.plus(buttons_height, Number(20.0)),
            )?;
            u.set(
                u.get(this, "btnPromo")?,
                "label",
                u.send(
                    u.class("survarium.menu.Settings")?,
                    "get_label",
                    &[u.text("btn_promo_key_label")],
                )?,
            )?;
            u.set(
                u.get(this, "background")?,
                "height",
                u.add(&[
                    u.path(this, &["btnPromo", "height"])?,
                    u.path(this, &["btnPromo", "y"])?,
                    Number(14.0),
                ]),
            )?;
        } else {
            u.set(u.get(this, "btnPromo")?, "visible", Flag(false))?;
            u.set(u.get(this, "btnPromo")?, "y", Number(0.0))?;
            u.set(
                u.get(this, "background")?,
                "height",
                u.plus(buttons_height, Number(26.0)),
            )?;
        }
        u.set(
            u.get(this, "tiledSprite")?,
            "height",
            Number(
                (u.number(u.path(this, &["background", "height"])?))
                    - (u.number(u.path(this, &["tiledSprite", "y"])?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn sim_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("menu_button"),
                u.get(
                    u.at(
                        u.path(this, &["menu_buttons", "dataProvider"])?,
                        button_index,
                    )?,
                    "action",
                )?,
            ],
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "menu_buttons")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.list(&[
                    u.record(&[("label", u.text("назад")), ("action", u.text("close"))]),
                    u.record(&[
                        ("label", u.text("настройки")),
                        ("action", u.text("settings")),
                    ]),
                    u.record(&[("label", u.text("logout")), ("action", u.text("logoout"))]),
                    u.record(&[
                        ("label", u.text("выход в виндовс")),
                        ("action", u.text("exit")),
                    ]),
                ])],
            )?,
        )?;
        u.put(
            u.get(this, "_actions")?,
            u.text("close"),
            u.get(this, "closeMe")?,
        )?;
        u.put(
            u.get(this, "_actions")?,
            u.text("settings"),
            u.get(this, "showSettings")?,
        )?;
        u.put(
            u.get(this, "_actions")?,
            u.text("logoout"),
            u.get(this, "logout")?,
        )?;
        u.put(
            u.get(this, "_actions")?,
            u.text("exit_to_os"),
            u.get(this, "exitGame")?,
        )?;
        u.put(
            u.get(this, "_actions")?,
            u.text("leave_match"),
            u.get(this, "exitBattle")?,
        )?;
        u.send(
            u.get(this, "menu_buttons")?,
            "addEventListener",
            &[u.text("buttonSelect"), u.get(this, "takeAction")?],
        )?;
        u.send(
            u.get(this, "btnPromo")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "showPromo")?],
        )?;
        u.send(
            u.get(this, "tiledSprite")?,
            "setTile",
            &[u.construct(u.class("HintLinePattern")?, &[])?],
        )?;
        Ok(Undefined)
    }

    fn handle_promo_key_validation(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let is_valid = Flag(u.truth(Value::arg(args, 0)));
        let warning_text = u.coerce(Value::arg(args, 1), Kind::String);
        u.send(
            u.get(this, "_promoMessage")?,
            "handleCodeValidation",
            &[is_valid, warning_text],
        )?;
        Ok(Undefined)
    }

    fn show_promo(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_promoMessage",
            u.send(
                u.class("survarium.controls.Message")?,
                "showMessage",
                &[
                    u.text("promo"),
                    u.record(&[
                        (
                            "label_ok",
                            u.send(
                                u.class("survarium.menu.Settings")?,
                                "get_label",
                                &[u.text("button_ok")],
                            )?,
                        ),
                        (
                            "default_text",
                            u.send(
                                u.class("survarium.menu.Settings")?,
                                "get_label",
                                &[u.text("enter_promo_key")],
                            )?,
                        ),
                    ]),
                    Flag(true),
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn on_close(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("menu_button"), u.text("back")],
        )?;
        Ok(Undefined)
    }

    fn take_action(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let action = u.coerce(
            u.get(
                u.at(
                    u.path(this, &["menu_buttons", "dataProvider"])?,
                    u.get(event, "index")?,
                )?,
                "action",
            )?,
            Kind::String,
        );
        u.set(this, "_current_action", action)?;
        if u.is(
            u.at(u.get(this, "_actions")?, action)?,
            u.class("Function")?,
        ) {
            u.call(u.at(u.get(this, "_actions")?, action)?, &[])?;
        } else {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("menu_button"), action],
            )?;
        }
        u.set(u.get(this, "menu_buttons")?, "selectedIndex", Number(-1.0))?;
        Ok(Undefined)
    }

    fn exit_battle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[
                u.text("apply"),
                u.record(&[
                    (
                        "text",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("exit_match_confirm_text")],
                        )?,
                    ),
                    (
                        "label_ok",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("exit_match_confirm_accept")],
                        )?,
                    ),
                    (
                        "label_cancel",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("exit_match_confirm_cancel")],
                        )?,
                    ),
                    ("onYes", u.get(this, "action_accept")?),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn close_me(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("hide_menu")],
        )?;
        Ok(Undefined)
    }

    fn show_settings(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.call(
            u.at(u.get(this, "parent")?, u.text("show_settings"))?,
            &[Flag(true)],
        )?;
        Ok(Undefined)
    }

    fn logout(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(u.class("ExternalInterface")?, "call", &[u.text("logout")])?;
        Ok(Undefined)
    }

    fn exit_game(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[
                u.text("apply"),
                u.record(&[
                    (
                        "text",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("exit_game_confirm_text")],
                        )?,
                    ),
                    (
                        "label_ok",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("exit_game_confirm_accept")],
                        )?,
                    ),
                    (
                        "label_cancel",
                        u.send(
                            u.class("survarium.menu.Settings")?,
                            "get_label",
                            &[u.text("exit_game_confirm_cancel")],
                        )?,
                    ),
                    ("onYes", u.get(this, "action_accept")?),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn action_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("menu_button"), u.get(this, "_current_action")?],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_actions", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "_current_action", u.text(""))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod bind_key_render {
    use super::*;
    pub const BIND_KEY_RENDER: Panel = Panel {
        name: "survarium.menu.BindKeyRender",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[Field("START_KEYBIND", Kind::String)],
        instance: &[
            Field("btn_key", Kind::Reference),
            Field("chk_toggle", Kind::Reference),
            Field("back", Kind::Reference),
            Field("_enter_mode", Kind::Boolean),
            Write("selected", set_selected),
            Write("data", set_data),
            Method("handleInput", handle_input),
            Method("configUI", config_ui),
            Method("overBtn", over_btn),
            Method("upBtn", up_btn),
            Method("changeFocus", change_focus),
            Method("updateText", update_text),
            Method("startKey", start_key),
            Method("onMe", on_me),
            Method("endKey", end_key),
            Method("onCheckBox", on_check_box),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn set_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "selected",
            value,
        )?;
        if !(u.truth(value)) {
            u.set(u.get(this, "btn_key")?, "selected", Flag(false))?;
            u.set(u.get(this, "btn_key")?, "displayFocus", Flag(false))?;
            u.set(u.get(this, "chk_toggle")?, "displayFocus", Flag(false))?;
            u.send(u.get(this, "btn_key")?, "invalidateState", &[])?;
            u.send(this, "changeFocus", &[])?;
        }
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(value)) {
            return Ok(Undefined);
        }
        if u.get(value, "defKey")?.missing() {
            u.set(value, "defKey", u.get(value, "key")?)?;
        }
        if u.get(value, "defToggle")?.missing() {
            u.set(value, "defToggle", u.get(value, "toggle")?)?;
        }
        u.set(this, "_data", value)?;
        if u.truth(u.get(value, "enter")?) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("Event")?,
                    &[u.get(u.class("Event")?, "CHANGE")?, Flag(true)],
                )?],
            )?;
            u.set(this, "_enter_mode", Flag(false))?;
            u.set(value, "enter", Flag(false))?;
        }
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        u.send(event, "preventDefault", &[])?;
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                0
            } else if case_value == u.get(u.class("Keyboard")?, "LEFT")? {
                1
            } else if case_value == u.get(u.class("Keyboard")?, "RIGHT")? {
                2
            } else if case_value == u.get(u.class("Keyboard")?, "ESCAPE")? {
                3
            } else {
                4
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyDown")) {
                    if !(u.truth(u.get(this, "_enter_mode")?)) {
                        if u.equals(u.path(this, &["btn_key", "displayFocus"])?, Flag(true)) {
                            u.send(this, "startKey", &[Null])?;
                        } else if u
                            .equals(u.path(this, &["chk_toggle", "displayFocus"])?, Flag(true))
                        {
                            u.set(
                                u.get(this, "chk_toggle")?,
                                "selected",
                                Flag(!(u.truth(u.path(this, &["chk_toggle", "selected"])?))),
                            )?;
                            u.send(this, "onCheckBox", &[])?;
                        }
                    } else {
                        u.send(this, "endKey", &[])?;
                    }
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if (((u.equals(u.get(details, "value")?, u.text("keyDown")))
                    && (u.equals(u.path(this, &["chk_toggle", "displayFocus"])?, Flag(false))))
                    && (!(u.truth(u.get(this, "_enter_mode")?))))
                    && (u.truth(u.path(this, &["chk_toggle", "visible"])?))
                {
                    u.set(u.get(this, "btn_key")?, "displayFocus", Flag(false))?;
                    u.set(u.get(this, "chk_toggle")?, "displayFocus", Flag(true))?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 2 {
                if (u.equals(u.get(details, "value")?, u.text("keyDown")))
                    && (u.equals(u.path(this, &["btn_key", "displayFocus"])?, Flag(false)))
                {
                    u.set(u.get(this, "btn_key")?, "displayFocus", Flag(true))?;
                    u.set(u.get(this, "chk_toggle")?, "displayFocus", Flag(false))?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 3 {
                if u.equals(u.get(details, "value")?, u.text("keyDown")) {
                    u.send(this, "endKey", &[])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "configUI",
            &[],
        )?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "constraintsDisabled", Flag(true))?;
        u.set(
            u.get(this, "textField")?,
            "tabEnabled",
            u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?,
        )?;
        u.set(u.get(this, "btn_key")?, "enabled", u.get(this, "enabled")?)?;
        u.set(u.get(this, "btn_key")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btn_key")?, "focusable", Flag(false))?;
        u.set(u.get(this, "btn_key")?, "focusTarget", this)?;
        u.set(u.get(this, "btn_key")?, "tabEnabled", Flag(false))?;
        u.set(u.get(this, "btn_key")?, "mouseEnabled", Flag(true))?;
        u.set(
            u.get(this, "chk_toggle")?,
            "enabled",
            u.get(this, "enabled")?,
        )?;
        u.set(u.get(this, "chk_toggle")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "chk_toggle")?, "focusTarget", this)?;
        u.set(u.get(this, "chk_toggle")?, "tabEnabled", Flag(false))?;
        u.set(u.get(this, "chk_toggle")?, "mouseEnabled", Flag(true))?;
        u.set(this, "mouseChildren", Flag(true))?;
        u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "back")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "back")?, "mouseChildren", Flag(false))?;
        u.set(this, "doubleClickEnabled", Flag(true))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "startKey")?,
            ],
        )?;
        u.send(
            u.get(this, "btn_key")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "startKey")?,
            ],
        )?;
        u.send(
            u.get(this, "btn_key")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "overBtn")?,
            ],
        )?;
        u.send(
            u.get(this, "btn_key")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "upBtn")?,
            ],
        )?;
        u.send(
            u.get(this, "chk_toggle")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onCheckBox")?],
        )?;
        Ok(Undefined)
    }

    fn over_btn(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "btn_key")?, "gotoAndStop", &[u.text("over_k")])?;
        Ok(Undefined)
    }

    fn up_btn(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "btn_key")?, "gotoAndStop", &[u.text("up_k")])?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
            u.send(this, "setState", &[u.text("focused")])?;
        } else {
            u.send(this, "setState", &[u.text("default")])?;
        }
        if u.truth(u.get(this, "_displayFocus")?) {
            u.send(this, "setState", &[u.text("over")])?;
            u.set(u.get(this, "btn_key")?, "selected", Flag(true))?;
            u.set(u.get(this, "btn_key")?, "displayFocus", Flag(true))?;
        } else {
            u.send(this, "setState", &[u.text("up")])?;
            u.set(u.get(this, "btn_key")?, "displayFocus", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "mouseChildren", Flag(true))?;
        if !(u.truth(u.get(this, "data")?)) {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "textField")?,
            "text",
            u.path(this, &["data", "label"])?,
        )?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.set(
                u.get(this, "btn_key")?,
                "label",
                u.path(this, &["data", "key"])?,
            )?;
            u.send(u.get(this, "btn_key")?, "gotoAndStop", &[u.text("up_k")])?;
        }
        if u.path(this, &["_data", "toggle"])?.missing() {
            u.set(u.get(this, "chk_toggle")?, "visible", Flag(false))?;
        } else {
            u.set(u.get(this, "chk_toggle")?, "visible", Flag(true))?;
            u.set(
                u.get(this, "chk_toggle")?,
                "selected",
                u.path(this, &["_data", "toggle"])?,
            )?;
        }
        u.set(
            u.get(this, "btn_key")?,
            "enabled",
            Flag(!u.equals(u.path(this, &["_data", "type"])?, Number(0.0))),
        )?;
        Ok(Undefined)
    }

    fn start_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let _ = Value::arg(args, 0);
        if !(u.truth(u.path(this, &["btn_key", "enabled"])?)) {
            return Ok(Undefined);
        }
        u.send(u.get(this, "btn_key")?, "gotoAndStop", &[u.text("down_k")])?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("start_bind_key"),
                u.path(this, &["data", "action_id"])?,
            ],
        )?;
        u.set(this, "_enter_mode", Flag(true))?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CANCEL")?,
                u.get(this, "onMe")?,
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("survarium.menu.BindKeyRender")?, "START_KEYBIND")?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn on_me(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "endKey", &[])?;
        Ok(Undefined)
    }

    fn end_key(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let list = Null;
        if u.equals(u.get(this, "_enter_mode")?, Flag(false)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "stage")?) {
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[u.get(u.class("Event")?, "CANCEL")?, u.get(this, "onMe")?],
            )?;
        }
        if u.truth(list) {
            u.set(u.get(this, "stage")?, "focus", list)?;
            u.set(list, "selectedIndex", u.get(this, "index")?)?;
        }
        if (u.truth(u.get(this, "data")?)) && (u.path(this, &["data", "key"])?.missing()) {
            u.set(u.get(this, "data")?, "key", u.text("LOL"))?;
        }
        if u.truth(u.get(this, "data")?) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("end_bind_key"),
                    u.get(this, "index")?,
                    u.path(this, &["data", "name"])?,
                ],
            )?;
            u.send(u.get(this, "btn_key")?, "gotoAndStop", &[u.text("up_k")])?;
            u.set(
                u.get(this, "btn_key")?,
                "label",
                u.path(this, &["data", "key"])?,
            )?;
        }
        _ = u.cast(
            u.path(this, &["parent", "parent"])?,
            u.class("scaleform.clik.controls.TileList")?,
        );
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("Event")?, "CHANGE")?, Flag(true)],
            )?],
        )?;
        u.set(this, "_enter_mode", Flag(false))?;
        Ok(Undefined)
    }

    fn on_check_box(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "_data")?,
            "toggle",
            u.path(this, &["chk_toggle", "selected"])?,
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("Event")?, "CHANGE")?, Flag(true)],
            )?],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "START_KEYBIND", u.text("startBindKey"))?;
        Ok(Undefined)
    }
}

pub mod option_slider {
    use super::*;
    pub const OPTION_SLIDER: Panel = Panel {
        name: "survarium.menu.OptionSlider",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("FIELD_BACK", Kind::Uint),
            Field("FIELD_REST", Kind::Uint),
            Field("FIELD_OVER", Kind::Uint),
            Field("FIELD_FOCUSED", Kind::Uint),
            Method("hundredths", hundredths),
        ],
        instance: &[
            Field("textField", Kind::Reference),
            Field("textFieldValue", Kind::Reference),
            Field("slider", Kind::Reference),
            Field("checkBox", Kind::Reference),
            Field("format", Kind::Reference),
            Field("typedStep", Kind::Number),
            Field("_defaultValue", Kind::Number),
            Field("_editable", Kind::Boolean),
            Field("_greyed", Kind::Boolean),
            Field("_over", Kind::Boolean),
            Read("editable", get_editable),
            Write("editable", set_editable),
            Method("spanLabel", span_label),
            Write("greyed", set_greyed),
            Read("focused", get_focused),
            Method("paintField", paint_field),
            Method("onTextPress", on_text_press),
            Method("onPressEnd", on_press_end),
            Method("onTextFocusIn", on_text_focus_in),
            Method("selectAll", select_all),
            Method("onTextOver", on_text_over),
            Method("onTextOut", on_text_out),
            Method("onTextKey", on_text_key),
            Method("onTextFocusOut", on_text_focus_out),
            Method("applyText", apply_text),
            Method("onSliderThumbClick", on_slider_thumb_click),
            Method("resetScreenAdjust", reset_screen_adjust),
            Write("defaultValue", set_default_value),
            Read("selectedIndex", get_selected_index),
            Write("label", set_label),
            Read("value", get_value),
            Write("dataProvider", set_data_provider),
            Write("selectedIndex", set_selected_index),
            Method("onSliderChange", on_slider_change),
            Method("showValue", show_value),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_editable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_editable")?)))
    }

    fn set_editable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));

        let mut listener: Value;
        if u.equals(value, u.get(this, "_editable")?) {
            return Ok(Undefined);
        }
        u.set(this, "_editable", value)?;
        let field = u.get(this, "textFieldValue")?;
        u.set(
            field,
            "type",
            if u.truth(value) {
                u.get(u.class("TextFieldType")?, "INPUT")?
            } else {
                u.get(u.class("TextFieldType")?, "DYNAMIC")?
            },
        )?;
        u.set(field, "selectable", u.set(field, "mouseEnabled", value)?)?;
        u.set(field, "tabEnabled", Flag(false))?;
        let listeners = u.list(&[
            u.list(&[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onTextPress")?,
            ]),
            u.list(&[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "onTextFocusIn")?,
            ]),
            u.list(&[
                u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
                u.get(this, "onTextKey")?,
            ]),
            u.list(&[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onTextFocusOut")?,
            ]),
            u.list(&[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "onTextOver")?,
            ]),
            u.list(&[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "onTextOut")?,
            ]),
        ]);
        {
            let iteration_values = listeners;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                listener = u.at(iteration_values, key_of)?;
                if u.truth(value) {
                    u.send(
                        field,
                        "addEventListener",
                        &[
                            u.at(listener, Number(0.0))?,
                            u.at(listener, Number(1.0))?,
                            Flag(false),
                            Number(0.0),
                            Flag(true),
                        ],
                    )?;
                } else {
                    u.send(
                        field,
                        "removeEventListener",
                        &[u.at(listener, Number(0.0))?, u.at(listener, Number(1.0))?],
                    )?;
                }
            }
        }
        if u.truth(value) {
            u.set(field, "maxChars", Number(6.0))?;
            u.set(field, "restrict", u.text("0-9.,"))?;
            u.set(
                field,
                "backgroundColor",
                u.get(u.class("survarium.menu.OptionSlider")?, "FIELD_BACK")?,
            )?;
        }
        u.set(field, "background", value)?;
        u.send(this, "paintField", &[])?;
        Ok(Undefined)
    }

    fn span_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "textField")?,
            "width",
            Number(
                (u.number(u.get(
                    u.send(u.get(this, "textFieldValue")?, "getBounds", &[this])?,
                    "right",
                )?)) - (u.number(u.path(this, &["textField", "x"])?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_greyed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_greyed", value)?;
        u.set(u.get(this, "slider")?, "enabled", Flag(!(u.truth(value))))?;
        u.set(this, "mouseChildren", Flag(!(u.truth(value))))?;
        if (u.truth(value)) && (u.truth(u.get(this, "focused")?)) {
            u.set(u.get(this, "stage")?, "focus", Null)?;
        }
        u.send(this, "paintField", &[])?;
        Ok(Undefined)
    }

    fn get_focused(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "stage")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.path(this, &["stage", "focus"])?,
                    u.get(this, "textFieldValue")?,
                ))
            }
        })))
    }

    fn paint_field(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let field = u.get(this, "textFieldValue")?;
        u.set(field, "border", {
            let test = u.get(this, "_editable")?;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(this, "_greyed")?)))
            }
        })?;
        u.set(
            field,
            "borderColor",
            if u.truth(u.get(this, "focused")?) {
                u.get(u.class("survarium.menu.OptionSlider")?, "FIELD_FOCUSED")?
            } else {
                if u.truth(u.get(this, "_over")?) {
                    u.get(u.class("survarium.menu.OptionSlider")?, "FIELD_OVER")?
                } else {
                    u.get(u.class("survarium.menu.OptionSlider")?, "FIELD_REST")?
                }
            },
        )?;
        Ok(Undefined)
    }

    fn on_text_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.truth(u.get(this, "_greyed")?) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "focused")?)) {
            if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isScaleform")?) {
                u.send(
                    u.class("scaleform.gfx.FocusManager")?,
                    "setFocus",
                    &[
                        u.get(this, "textFieldValue")?,
                        if u.is(e, u.class("scaleform.gfx.MouseEventEx")?) {
                            u.get(
                                u.cast(e, u.class("scaleform.gfx.MouseEventEx")?),
                                "mouseIdx",
                            )?
                        } else {
                            Number(0.0)
                        },
                    ],
                )?;
            } else if !u.get(this, "stage")?.missing() {
                u.set(
                    u.get(this, "stage")?,
                    "focus",
                    u.get(this, "textFieldValue")?,
                )?;
            }
        }
        u.send(this, "selectAll", &[])?;
        u.send(
            u.get(this, "textFieldValue")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "onPressEnd")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(this, "paintField", &[])?;
        Ok(Undefined)
    }

    fn on_press_end(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "textFieldValue")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "onPressEnd")?,
            ],
        )?;
        u.send(this, "selectAll", &[])?;
        Ok(Undefined)
    }

    fn on_text_focus_in(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "selectAll", &[])?;
        u.send(this, "paintField", &[])?;
        Ok(Undefined)
    }

    fn select_all(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "textFieldValue")?,
            "setSelection",
            &[Number(0.0), u.path(this, &["textFieldValue", "length"])?],
        )?;
        Ok(Undefined)
    }

    fn on_text_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_over", Flag(true))?;
        u.send(this, "paintField", &[])?;
        Ok(Undefined)
    }

    fn on_text_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_over", Flag(false))?;
        u.send(this, "paintField", &[])?;
        Ok(Undefined)
    }

    fn on_text_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.equals(u.get(e, "keyCode")?, u.get(u.class("Keyboard")?, "ENTER")?) {
            u.send(this, "applyText", &[])?;
            if u.truth(u.get(this, "focused")?) {
                u.set(u.get(this, "stage")?, "focus", Null)?;
            }
        }
        Ok(Undefined)
    }

    fn on_text_focus_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "textFieldValue")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "onPressEnd")?,
            ],
        )?;
        u.send(this, "applyText", &[])?;
        u.send(this, "paintField", &[])?;
        Ok(Undefined)
    }

    fn apply_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let text = u.coerce(
            u.send(
                u.send(
                    u.send(
                        u.path(this, &["textFieldValue", "text"])?,
                        "split",
                        &[u.text(",")],
                    )?,
                    "join",
                    &[u.text(".")],
                )?,
                "replace",
                &[u.pattern("^\\s*x", "i")?, u.text("")],
            )?,
            Kind::String,
        );
        let typed = Number(u.number(
            if u.truth(u.send(u.pattern("\\d", "")?, "test", &[text])?) {
                Number(u.number(text))
            } else {
                Number(f64::NAN)
            },
        ));
        if u.truth(u.builtin(Builtin::IsNan, &[typed])?) {
            u.send(this, "showValue", &[])?;
            return Ok(Undefined);
        }
        let held = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                u.path(this, &["slider", "minimum"])?,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[u.path(this, &["slider", "maximum"])?, typed],
                )?,
            ],
        )?));
        let value = Number(u.number(u.send(
            u.class("survarium.menu.OptionSlider")?,
            "hundredths",
            &[Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (u.number(held)) / (u.number(u.get(this, "typedStep")?)),
                    )],
                )?)) * (u.number(u.get(this, "typedStep")?)),
            )],
        )?));
        if u.equals(value, u.path(this, &["slider", "position"])?) {
            u.send(this, "showValue", &[])?;
            return Ok(Undefined);
        }
        u.set(this, "selectedIndex", value)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.IndexEvent")?,
                &[u.text("clikIndexChange")],
            )?],
        )?;
        Ok(Undefined)
    }

    fn on_slider_thumb_click(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn reset_screen_adjust(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!(u.truth(u.get(this, "_editable")?)))
            && (!u.equals(
                u.path(this, &["slider", "value"])?,
                u.get(this, "_defaultValue")?,
            ))
        {
            u.set(
                u.get(this, "slider")?,
                "value",
                u.get(this, "_defaultValue")?,
            )?;
        }
        Ok(Undefined)
    }

    fn set_default_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(
            this,
            "_defaultValue",
            u.send(
                u.class("survarium.menu.OptionSlider")?,
                "hundredths",
                &[value],
            )?,
        )?;
        Ok(Undefined)
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["slider", "position"])?)))
    }

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.truth(u.get(this, "textField")?) {
            u.set(u.get(this, "textField")?, "text", value)?;
        }
        Ok(Undefined)
    }

    fn get_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["slider", "value"])?)))
    }

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(u.get(this, "slider")?, "maximum", u.get(value, "maximum")?)?;
        u.set(u.get(this, "slider")?, "minimum", u.get(value, "minimum")?)?;
        u.set(
            value,
            "snapInterval",
            u.send(
                u.class("survarium.menu.OptionSlider")?,
                "hundredths",
                &[u.get(value, "snapInterval")?],
            )?,
        )?;
        u.set(
            u.get(this, "slider")?,
            "snapInterval",
            u.get(value, "snapInterval")?,
        )?;
        u.send(u.get(this, "slider")?, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.truth(u.get(this, "slider")?) {
            u.set(
                u.get(this, "slider")?,
                "position",
                u.send(
                    u.class("survarium.menu.OptionSlider")?,
                    "hundredths",
                    &[value],
                )?,
            )?;
            u.send(u.get(this, "slider")?, "invalidateData", &[])?;
        }
        u.send(this, "showValue", &[])?;
        Ok(Undefined)
    }

    fn on_slider_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "showValue", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.IndexEvent")?,
                &[u.text("clikIndexChange")],
            )?],
        )?;
        Ok(Undefined)
    }

    fn show_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let shown: Value;
        if u.truth(u.get(this, "textFieldValue")?) {
            shown = Number(u.number(u.send(
                u.class("survarium.menu.OptionSlider")?,
                "hundredths",
                &[u.path(this, &["slider", "position"])?],
            )?));
            u.set(
                u.get(this, "textFieldValue")?,
                "text",
                if !u.get(this, "format")?.missing() {
                    u.send(this, "format", &[shown])?
                } else {
                    u.string(shown)
                },
            )?;
        }
        Ok(Undefined)
    }

    fn hundredths(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        Ok(Number(
            (u.number(u.send(
                u.class("Math")?,
                "round",
                &[Number((u.number(value)) * (100.0))],
            )?)) / (100.0),
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FIELD_BACK", Number(1184790.0))?;
        u.set(this, "FIELD_REST", Number(3355959.0))?;
        u.set(this, "FIELD_OVER", Number(4803405.0))?;
        u.set(this, "FIELD_FOCUSED", Number(6908781.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "typedStep", Number(0.01))?;
        u.set(this, "_defaultValue", Number(1.0))?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            u.get(this, "slider")?,
            "addEventListener",
            &[u.text("valueChange"), u.get(this, "onSliderChange")?],
        )?;
        u.send(
            u.path(this, &["slider", "thumb"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onSliderThumbClick")?],
        )?;
        u.set(
            u.get(this, "textFieldValue")?,
            "doubleClickEnabled",
            Flag(true),
        )?;
        u.send(
            u.get(this, "textFieldValue")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "resetScreenAdjust")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod settings {
    use super::*;
    pub const SETTINGS: Panel = Panel {
        name: "survarium.menu.Settings",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("KEYS_TAB", Kind::Int),
            Field("_labels_dict", Kind::Reference),
            Field("HUD_OPTIONS", Kind::Reference),
            Field("MAP_OPTIONS", Kind::Reference),
            Field("RESTART_GAP", Kind::Number),
            Method("get_label", get_label),
            Field("INVERTED", Kind::Reference),
            Field("VOICE_GAP", Kind::Number),
            Field("GAME_LIST_GAP", Kind::Number),
            Field("LEFT_COLUMN_END", Kind::Number),
            Field("BUTTONS_GAP", Kind::Number),
            Field("GROUP_GAP", Kind::Number),
        ],
        instance: &[
            Field("_ignoreChange", Kind::Boolean),
            Field("_lastIndex", Kind::Uint),
            Field("_changes", Kind::Int),
            Field("_changed", Kind::Reference),
            Field("_elements", Kind::Reference),
            Field("_setters", Kind::Reference),
            Field("_keys", Kind::Reference),
            Field("_content", Kind::Reference),
            Field("_labels", Kind::Reference),
            Field("_content_values", Kind::Reference),
            Field("_labels_map", Kind::Reference),
            Field("_element_map", Kind::Reference),
            Field("_tabs_map", Kind::Reference),
            Field("tabs", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("settings_content", Kind::Reference),
            Field("btn_cancel", Kind::Reference),
            Field("btn_accept", Kind::Reference),
            Field("btn_close", Kind::Reference),
            Field("bottomContainer", Kind::Reference),
            Field("_exitLabel", Kind::String),
            Field("_cancelLabel", Kind::String),
            Field("_language", Kind::Reference),
            Field("_hudGroup", Kind::Reference),
            Field("_tankAutostart", Kind::Reference),
            Field("_perfReadout", Kind::Reference),
            Field("_gameplaySpacing", Kind::Reference),
            Field("_crosshair", Kind::Reference),
            Field("_hitMarkers", Kind::Reference),
            Field("_renderer", Kind::Reference),
            Field("_restartNote", Kind::Reference),
            Field("_hudTexts", Kind::Reference),
            Field("_mouse", Kind::Reference),
            Field("_aims", Kind::Reference),
            Field("_accel", Kind::Reference),
            Field("_fov", Kind::Reference),
            Field("_weaponView", Kind::Reference),
            Field("_micTest", Kind::Reference),
            Field("_microphone", Kind::Reference),
            Field("_controlsSpacing", Kind::Reference),
            Field("_keysWindow", Kind::Reference),
            Field("_holdTime", Kind::Reference),
            Write("x", set_x),
            Write("y", set_y),
            Method("setDataProvider", set_data_provider),
            Method("setValue", set_value),
            Method("setValues", set_values),
            Method("setKeybindings", set_keybindings),
            Method("setKeybind", set_keybind),
            Method("setBindingKeys", set_binding_keys),
            Method("setLanguage", set_language),
            Method("setCheckOption", set_check_option),
            Method("setSliderOption", set_slider_option),
            Method("setMicTest", set_mic_test),
            Method("setMicrophone", set_microphone),
            Method("setWeaponViewTexts", set_weapon_view_texts),
            Method("setHudTexts", set_hud_texts),
            Method("applyHudTexts", apply_hud_texts),
            Method("restartText", restart_text),
            Method("showRestart", show_restart),
            Method("flip", flip),
            Method("selectIndex", select_index),
            Method("setSettings", set_settings),
            Method("hide", hide),
            Method("setLabels", set_labels),
            Method("create_labels", create_labels),
            Method("applyKeys", apply_keys),
            Method("onAccept", on_accept),
            Method("onCancel", on_cancel),
            Method("onExit", on_exit),
            Method("configUI", config_ui),
            Method("create_content", create_content),
            Method("layoutVoice", layout_voice),
            Method("someOneSelected", some_one_selected),
            Method("someOneChangedIndex", some_one_changed_index),
            Method("someOneChangedData", some_one_changed_data),
            Method("languageChanged", language_changed),
            Method("closePanel", close_panel),
            Method("rendererChanged", renderer_changed),
            Method("microphoneChanged", microphone_changed),
            Method("fovChanged", fov_changed),
            Method("holdTimeChanged", hold_time_changed),
            Method("aimChanged", aim_changed),
            Method("aimNamed", aim_named),
            Method("aimOf", aim_of),
            Method("accelChanged", accel_changed),
            Method("controlsDefault", controls_default),
            Method("weaponViewChanged", weapon_view_changed),
            Method("listChanged", list_changed),
            Method("layoutGameplay", layout_gameplay),
            Method("onCrosshairPick", on_crosshair_pick),
            Method("crosshairChanged", crosshair_changed),
            Method("hitMarkersChanged", hit_markers_changed),
            Method("mouseChanged", mouse_changed),
            Method("layoutControls", layout_controls),
            Method("checkOptions", check_options),
            Method("checkNamed", check_named),
            Method("placePerfReadout", place_perf_readout),
            Method("checkOf", check_of),
            Method("onCheckSelect", on_check_select),
            Method("checkChanged", check_changed),
            Method("checkButtons", check_buttons),
            Method("update_value", update_value),
            Method("update_values", update_values),
            Method("contre_pass_hide", contre_pass_hide),
            Method("contre_pass", contre_pass),
            Method("takeAction", take_action),
            Method("endRender", end_render),
            Method("onRenderValues", on_render_values),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        if !(u.truth(u.at(u.get(this, "_labels_dict")?, key)?)) {
            return Ok(u.coerce(u.plus(u.text("#"), key), Kind::String));
        }
        Ok(u.coerce(u.at(u.get(this, "_labels_dict")?, key)?, Kind::String))
    }

    fn set_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "x",
            Number(f64::from(u.int(value))),
        )?;
        Ok(Undefined)
    }

    fn set_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "y",
            Number(f64::from(u.int(value))),
        )?;
        Ok(Undefined)
    }

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let element_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let items = Value::arg(args, 2);

        if !(u.truth(items)) {
            return Ok(Undefined);
        }
        let control = u.at(
            u.get(this, "settings_content")?,
            u.at(u.at(u.get(this, "_element_map")?, tab_index)?, element_id)?,
        )?;
        if !(u.truth(control)) {
            return Ok(Undefined);
        }
        u.set(
            control,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[items])?,
        )?;
        Ok(Undefined)
    }

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let element_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let value = Number(u.number(Value::arg(args, 2)));
        let is_baseline = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(true))));
        let control: Value;
        u.put(
            u.at(u.get(this, "_content_values")?, tab_index)?,
            element_id,
            value,
        )?;
        if u.truth(is_baseline) {
            u.set(this, "_ignoreChange", Flag(true))?;
            control = u.at(
                u.get(this, "settings_content")?,
                u.at(u.at(u.get(this, "_element_map")?, tab_index)?, element_id)?,
            )?;
            u.put(u.get(this, "_elements")?, control, value)?;
        }
        u.send(this, "update_value", &[tab_index, element_id, is_baseline])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "endRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn set_values(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let values = Value::arg(args, 1);
        let is_baseline = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(true))));

        let mut control: Value;
        if !(u.truth(values)) {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);

        while u.compare(i, u.get(values, "length")?, Comparison::Less) {
            u.iteration()?;
            u.put(
                u.at(u.get(this, "_content_values")?, tab_index)?,
                u.get(u.at(values, i)?, "id")?,
                u.get(u.at(values, i)?, "value")?,
            )?;
            if u.truth(is_baseline) {
                control = u.at(
                    u.get(this, "settings_content")?,
                    u.at(
                        u.at(u.get(this, "_element_map")?, tab_index)?,
                        u.get(u.at(values, i)?, "id")?,
                    )?,
                )?;
                u.put(
                    u.get(this, "_elements")?,
                    control,
                    u.get(u.at(values, i)?, "value")?,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if u.equals(u.path(this, &["tabs", "selectedIndex"])?, tab_index) {
            u.send(this, "update_values", &[tab_index, is_baseline])?;
        }
        Ok(Undefined)
    }

    fn set_keybindings(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let keys = Value::arg(args, 0);

        u.set(this, "_keys", keys)?;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_keys", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(u.get(this, "_keys")?, i)?,
                "defKey",
                u.get(u.at(u.get(this, "_keys")?, i)?, "key")?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_keybind(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let action_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let key = u.coerce(Value::arg(args, 1), Kind::String);
        let is_default = Flag(u.truth(Value::arg(args, 2)));
        let mut i: Value;
        if u.truth(u.get(this, "_keys")?) {
            i = Number(0.0);

            while u.compare(i, u.path(this, &["_keys", "length"])?, Comparison::Less) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.get(this, "_keys")?, i)?, "action_id")?,
                    action_id,
                ) {
                    if u.truth(is_default) {
                        u.set(u.at(u.get(this, "_keys")?, i)?, "defKey", key)?;
                    } else {
                        u.set(u.at(u.get(this, "_keys")?, i)?, "enter", Flag(true))?;
                    }
                    u.set(u.at(u.get(this, "_keys")?, i)?, "key", key)?;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        if !(u.truth(is_default)) {
            u.set(
                u.get(this, "btn_cancel")?,
                "label",
                u.get(this, "_cancelLabel")?,
            )?;
            u.set(u.get(this, "btn_accept")?, "enabled", Flag(true))?;
            u.set(
                this,
                "_changes",
                u.plus(u.get(this, "_changes")?, Number(1.0)),
            )?;
        }
        if u.truth(u.path(this, &["settings_content", "keysLobby"])?) {
            u.send(
                u.path(this, &["settings_content", "keysLobby"])?,
                "invalidateData",
                &[],
            )?;
        }
        if u.truth(u.path(this, &["settings_content", "keysLobby"])?) {
            u.send(
                u.path(this, &["settings_content", "keysChat"])?,
                "invalidateData",
                &[],
            )?;
        }
        if u.truth(u.path(this, &["settings_content", "keysLobby"])?) {
            u.send(
                u.path(this, &["settings_content", "keysGame"])?,
                "invalidateData",
                &[],
            )?;
        }
        u.send(u.get(this, "_keysWindow")?, "refresh", &[])?;
        Ok(Undefined)
    }

    fn set_binding_keys(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let table = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(u.get(this, "_keysWindow")?, "answerKeys", &[table])?;
        u.send(
            this,
            "listChanged",
            &[
                u.get(this, "_keysWindow")?,
                u.path(this, &["_keysWindow", "holdsPending"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn set_language(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        u.send(u.get(this, "_language")?, "answer", &[values])?;
        u.send(this, "languageChanged", &[Null])?;
        u.send(this, "showRestart", &[])?;
        u.send(this, "layoutGameplay", &[])?;
        Ok(Undefined)
    }

    fn set_check_option(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.equals(u.at(values, Number(0.0))?, u.text("srp_weapon_fov_world")))
        {
            u.send(
                u.get(this, "_weaponView")?,
                "answerCheck",
                &[u.send(values, "slice", &[Number(1.0)])?],
            )?;
            u.send(this, "weaponViewChanged", &[Null])?;
            return Ok(Undefined);
        }
        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.equals(
                u.at(values, Number(0.0))?,
                u.text("srp_mouse_vertical_locked"),
            ))
        {
            u.send(
                u.get(this, "_mouse")?,
                "answerLock",
                &[u.send(values, "slice", &[Number(1.0)])?],
            )?;
            u.send(this, "mouseChanged", &[Null])?;
            u.send(this, "layoutControls", &[])?;
            return Ok(Undefined);
        }
        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.equals(u.at(values, Number(0.0))?, u.text("srp_hide_crosshair")))
        {
            u.send(
                u.get(this, "_crosshair")?,
                "answer",
                &[u.send(values, "slice", &[Number(1.0)])?],
            )?;
            u.send(this, "crosshairChanged", &[Null])?;
            return Ok(Undefined);
        }
        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.equals(u.at(values, Number(0.0))?, u.text("srp_hide_hit_markers")))
        {
            u.send(
                u.get(this, "_hitMarkers")?,
                "answer",
                &[u.send(values, "slice", &[Number(1.0)])?],
            )?;
            u.send(this, "hitMarkersChanged", &[Null])?;
            return Ok(Undefined);
        }
        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.truth(u.send(
                u.class("SrpRendererChoice")?,
                "named",
                &[u.at(values, Number(0.0))?],
            )?))
        {
            u.send(u.get(this, "_renderer")?, "answer", &[values])?;
            u.send(this, "rendererChanged", &[Null])?;
            u.send(this, "showRestart", &[])?;
            return Ok(Undefined);
        }
        u.send(u.get(this, "_hudGroup")?, "answer", &[values])?;
        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.equals(
                u.at(values, Number(0.0))?,
                u.path(this, &["_tankAutostart", "name"])?,
            ))
        {
            u.send(
                u.get(this, "_tankAutostart")?,
                "answer",
                &[u.send(values, "slice", &[Number(1.0), Number(3.0)])?],
            )?;
        }
        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.equals(
                u.at(values, Number(0.0))?,
                u.path(this, &["_perfReadout", "name"])?,
            ))
        {
            u.send(
                u.get(this, "_perfReadout")?,
                "answer",
                &[u.send(values, "slice", &[Number(1.0), Number(3.0)])?],
            )?;
        }
        let option = if u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater) {
            u.send(this, "checkNamed", &[u.at(values, Number(0.0))?])?
        } else {
            Null
        };
        if !option.missing() {
            u.send(this, "checkChanged", &[option])?;
        }
        Ok(Undefined)
    }

    fn set_slider_option(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.equals(u.at(values, Number(0.0))?, u.text("uro_fov")))
        {
            u.send(u.get(this, "_fov")?, "answer", &[values])?;
            u.send(this, "fovChanged", &[Null])?;
            u.send(this, "layoutGameplay", &[])?;
            return Ok(Undefined);
        }
        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.truth(u.send(
                u.class("SrpWeaponView")?,
                "owns",
                &[u.at(values, Number(0.0))?],
            )?))
        {
            u.send(u.get(this, "_weaponView")?, "answerSlider", &[values])?;
            u.send(this, "weaponViewChanged", &[Null])?;
            u.send(this, "layoutGameplay", &[])?;
            return Ok(Undefined);
        }
        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.equals(u.at(values, Number(0.0))?, u.text("srp_hold_time")))
        {
            u.send(u.get(this, "_holdTime")?, "answer", &[values])?;
            u.send(this, "holdTimeChanged", &[Null])?;
            u.send(this, "layoutControls", &[])?;
            return Ok(Undefined);
        }
        let aim = if u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater) {
            u.send(this, "aimNamed", &[u.at(values, Number(0.0))?])?
        } else {
            Null
        };
        if !aim.missing() {
            u.send(aim, "answer", &[values])?;
            u.send(this, "aimChanged", &[Null])?;
            u.send(this, "layoutControls", &[])?;
            return Ok(Undefined);
        }
        if (u.compare(u.get(values, "length")?, Number(0.0), Comparison::Greater))
            && (u.truth(u.send(
                u.get(this, "_accel")?,
                "owns",
                &[u.at(values, Number(0.0))?],
            )?))
        {
            u.send(u.get(this, "_accel")?, "answer", &[values])?;
            u.send(this, "accelChanged", &[Null])?;
            u.send(this, "layoutControls", &[])?;
            return Ok(Undefined);
        }
        u.send(u.get(this, "_mouse")?, "answerVertical", &[values])?;
        u.send(this, "mouseChanged", &[Null])?;
        u.send(this, "layoutControls", &[])?;
        Ok(Undefined)
    }

    fn set_mic_test(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(u.get(this, "_micTest")?, "answer", &[text])?;
        Ok(Undefined)
    }

    fn set_microphone(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        u.send(u.get(this, "_microphone")?, "answer", &[values])?;
        u.send(this, "microphoneChanged", &[Null])?;
        u.send(this, "layoutVoice", &[])?;
        Ok(Undefined)
    }

    fn set_weapon_view_texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        u.send(u.get(this, "_weaponView")?, "answerTexts", &[values])?;
        u.send(this, "layoutGameplay", &[])?;
        Ok(Undefined)
    }

    fn set_hud_texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        if u.compare(
            u.get(values, "length")?,
            Number(15.0),
            Comparison::GreaterEqual,
        ) {
            u.set(this, "_hudTexts", values)?;
            u.send(this, "applyHudTexts", &[])?;
            u.send(
                u.get(this, "_renderer")?,
                "texts",
                &[
                    u.at(values, Number(6.0))?,
                    u.at(values, Number(7.0))?,
                    u.at(values, Number(9.0))?,
                    u.send(values, "slice", &[Number(10.0), Number(15.0)])?,
                ],
            )?;
            u.send(this, "restartText", &[u.at(values, Number(8.0))?])?;
        }
        if u.compare(
            u.get(values, "length")?,
            Number(21.0),
            Comparison::GreaterEqual,
        ) {
            u.send(
                u.get(this, "_keysWindow")?,
                "texts",
                &[
                    u.at(values, Number(15.0))?,
                    u.send(values, "slice", &[Number(16.0), Number(21.0)])?,
                ],
            )?;
        }
        if (u.compare(
            u.get(values, "length")?,
            Number(23.0),
            Comparison::GreaterEqual,
        )) && (u.equals(
            u.path(this, &["settings_content", "currentFrame"])?,
            Number(3.0),
        )) {
            u.send(
                u.path(this, &["_renderer", "effects"])?,
                "texts",
                &[u.send(values, "slice", &[Number(40.0)])?],
            )?;
            u.send(
                u.class("SrpRendererChoice")?,
                "hint",
                &[
                    u.path(this, &["_renderer", "borderless", "box"])?,
                    u.at(values, Number(21.0))?,
                ],
            )?;
            u.send(
                u.class("SrpRendererChoice")?,
                "hint",
                &[
                    u.path(this, &["settings_content", "_vsync"])?,
                    u.at(values, Number(22.0))?,
                ],
            )?;
            u.send(
                u.class("SrpVideoTab")?,
                "hints",
                &[
                    u.get(this, "settings_content")?,
                    u.get(this, "_renderer")?,
                    u.path(this, &["_perfReadout", "box"])?,
                    u.send(values, "slice", &[Number(23.0)])?,
                ],
            )?;
            u.send(u.path(this, &["_renderer", "needs"])?, "texts", &[values])?;
        }
        Ok(Undefined)
    }

    fn apply_hud_texts(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let c = u.get(this, "settings_content")?;
        if (u.get(this, "_hudTexts")?.missing())
            || (!u.equals(u.get(c, "currentFrame")?, Number(1.0)))
        {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_hudGroup")?,
            "title",
            &[u.at(u.get(this, "_hudTexts")?, Number(0.0))?],
        )?;
        u.set(
            u.get(c, "_setter_static_show_quests")?,
            "label",
            u.at(u.get(this, "_hudTexts")?, Number(1.0))?,
        )?;
        u.send(
            u.get(this, "_crosshair")?,
            "texts",
            &[
                u.at(u.get(this, "_hudTexts")?, Number(2.0))?,
                u.at(u.get(this, "_hudTexts")?, Number(3.0))?,
                u.at(u.get(this, "_hudTexts")?, Number(4.0))?,
            ],
        )?;
        u.set(
            u.get(c, "_setter_static_minimap")?,
            "label",
            u.at(u.get(this, "_hudTexts")?, Number(5.0))?,
        )?;
        Ok(Undefined)
    }

    fn restart_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);

        let note = u.get(this, "_restartNote")?;
        u.set(note, "text", text)?;
        u.set(
            note,
            "height",
            u.plus(u.get(note, "textHeight")?, Number(4.0)),
        )?;
        u.set(
            note,
            "y",
            u.plus(
                u.path(this, &["btn_accept", "y"])?,
                Number(
                    ((u.number(u.path(this, &["btn_accept", "height"])?))
                        - (u.number(u.get(note, "height")?)))
                        / (2.0),
                ),
            ),
        )?;
        u.send(this, "showRestart", &[])?;
        Ok(Undefined)
    }

    fn show_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "_restartNote")?, "visible", {
            let test = u.path(this, &["_language", "restart"])?;
            if u.truth(test) {
                test
            } else {
                u.path(this, &["_renderer", "restart"])?
            }
        })?;
        Ok(Undefined)
    }

    fn flip(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let value = Value::arg(args, 1);

        let on = Flag(u.truth(value));
        Ok(Flag(u.truth(
            if !u.equals(
                u.send(
                    u.get(u.class("survarium.menu.Settings")?, "INVERTED")?,
                    "indexOf",
                    &[u.get(control, "name")?],
                )?,
                Number(-1.0),
            ) {
                Flag(!(u.truth(on)))
            } else {
                on
            },
        )))
    }

    fn select_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(u.get(this, "tabs")?, "selectedIndex", tab_index)?;
        Ok(Undefined)
    }

    fn set_settings(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let settings = Value::arg(args, 1);
        u.put(u.get(this, "_content")?, tab_index, settings)?;
        if u.equals(tab_index, u.path(this, &["tabs", "selectedIndex"])?) {
            u.send(
                this,
                "create_labels",
                &[u.path(this, &["tabs", "selectedIndex"])?],
            )?;
            u.send(
                this,
                "create_content",
                &[u.at(
                    u.get(this, "_content")?,
                    u.path(this, &["tabs", "selectedIndex"])?,
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let message_data: Value;
        u.send(u.get(this, "_renderer")?, "close", &[])?;
        u.send(u.get(this, "_keysWindow")?, "close", &[])?;
        u.send(u.get(this, "_weaponView")?, "close", &[])?;
        u.send(u.get(this, "_micTest")?, "stop", &[])?;
        if u.truth(u.path(this, &["btn_accept", "enabled"])?) {
            message_data = u.record(&[
                (
                    "text",
                    u.at(
                        u.get(u.class("survarium.menu.Settings")?, "_labels_dict")?,
                        u.text("apply_changes_msg"),
                    )?,
                ),
                ("selectedIndex", u.get(this, "_lastIndex")?),
                ("onNo", u.get(this, "contre_pass_hide")?),
                ("onYes", u.get(this, "contre_pass_hide")?),
                (
                    "label_ok",
                    u.at(
                        u.get(u.class("survarium.menu.Settings")?, "_labels_dict")?,
                        u.text("button_ok"),
                    )?,
                ),
                (
                    "label_cancel",
                    u.at(
                        u.get(u.class("survarium.menu.Settings")?, "_labels_dict")?,
                        u.text("button_cancel"),
                    )?,
                ),
            ]);
            u.send(
                u.class("survarium.controls.Message")?,
                "showMessage",
                &[u.text("applySettings"), message_data, Flag(true)],
            )?;
        } else {
            u.set(this, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn set_labels(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let label_list = Value::arg(args, 0);

        let mut tab_index: Value;
        u.set(
            u.class("survarium.menu.Settings")?,
            "_labels_dict",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(this, "_labels", label_list)?;
        let tab_labels = u.construct(u.class("Array")?, &[])?;
        let mut tab_count = Number(f64::from(u.int(Number(1.0))));
        let mut i = Number(0.0);

        while u.compare(i, u.get(label_list, "length")?, Comparison::Less) {
            u.iteration()?;
            u.put(
                u.get(u.class("survarium.menu.Settings")?, "_labels_dict")?,
                u.get(u.at(label_list, i)?, "name")?,
                u.get(u.at(label_list, i)?, "label")?,
            )?;
            if u.equals(
                u.get(u.at(label_list, i)?, "name")?,
                u.text("settings_label"),
            ) {
                u.set(
                    u.get(this, "textFieldLabel")?,
                    "text",
                    u.get(u.at(label_list, i)?, "label")?,
                )?;
            } else if u.equals(u.get(u.at(label_list, i)?, "name")?, u.text("button_apply")) {
                u.set(
                    u.get(this, "btn_accept")?,
                    "label",
                    u.get(u.at(label_list, i)?, "label")?,
                )?;
            } else if u.equals(u.get(u.at(label_list, i)?, "name")?, u.text("button_exit")) {
                u.set(this, "_exitLabel", u.get(u.at(label_list, i)?, "label")?)?;
                u.set(
                    u.get(this, "btn_cancel")?,
                    "label",
                    u.get(u.at(label_list, i)?, "label")?,
                )?;
            } else if u.equals(
                u.get(u.at(label_list, i)?, "name")?,
                u.text("button_cancel"),
            ) {
                u.set(this, "_cancelLabel", u.get(u.at(label_list, i)?, "label")?)?;
                u.set(
                    u.get(this, "btn_cancel")?,
                    "label",
                    u.get(u.at(label_list, i)?, "label")?,
                )?;
            } else {
                tab_index = Number(f64::from(u.int(u.send(
                    u.get(this, "_tabs_map")?,
                    "indexOf",
                    &[u.get(u.at(label_list, i)?, "name")?],
                )?)));
                if !u.equals(tab_index, Number(-1.0)) {
                    u.put(tab_labels, tab_index, u.get(u.at(label_list, i)?, "label")?)?;
                    tab_count = Number(f64::from(u.int(u.plus(tab_count, Number(1.0)))));
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            u.get(this, "tabs")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[tab_labels])?,
        )?;
        u.set(u.get(this, "tabs")?, "selectedIndex", Number(0.0))?;
        u.send(
            this,
            "create_labels",
            &[
                if u.equals(u.path(this, &["tabs", "selectedIndex"])?, Number(-1.0)) {
                    Number(0.0)
                } else {
                    u.path(this, &["tabs", "selectedIndex"])?
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn create_labels(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut j: Value;
        let mut target: Value;
        if !(u.truth(u.at(u.get(this, "_labels_map")?, tab_index)?)) {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.get(u.at(u.get(this, "_labels_map")?, tab_index)?, "length")?,
            Comparison::Less,
        ) {
            u.iteration()?;
            j = Number(0.0);
            while u.compare(j, u.path(this, &["_labels", "length"])?, Comparison::Less) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.get(this, "_labels")?, j)?, "name")?,
                    u.at(u.at(u.get(this, "_labels_map")?, tab_index)?, i)?,
                ) {
                    target = u.at(
                        u.get(this, "settings_content")?,
                        u.at(u.at(u.get(this, "_labels_map")?, tab_index)?, i)?,
                    )?;
                    if !(u.truth(target)) {
                        j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                        continue;
                    }
                    if u.is(target, u.class("TextField")?) {
                        u.set(
                            target,
                            "text",
                            u.get(u.at(u.get(this, "_labels")?, j)?, "label")?,
                        )?;
                    } else if u.is(target, u.class("scaleform.clik.controls.Button")?) {
                        u.set(
                            target,
                            "label",
                            u.get(u.at(u.get(this, "_labels")?, j)?, "label")?,
                        )?;
                    }
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn apply_keys(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        if u.truth(u.get(this, "_keys")?) {
            if u.truth(u.path(this, &["settings_content", "keysLobby"])?) {
                u.set(
                    u.path(this, &["settings_content", "keysLobby"])?,
                    "dataProvider",
                    u.construct(u.class("scaleform.clik.data.DataProvider")?, &[])?,
                )?;
            }
            if u.truth(u.path(this, &["settings_content", "keysChat"])?) {
                u.set(
                    u.path(this, &["settings_content", "keysChat"])?,
                    "dataProvider",
                    u.construct(u.class("scaleform.clik.data.DataProvider")?, &[])?,
                )?;
            }
            if u.truth(u.path(this, &["settings_content", "keysGame"])?) {
                u.set(
                    u.path(this, &["settings_content", "keysGame"])?,
                    "dataProvider",
                    u.construct(u.class("scaleform.clik.data.DataProvider")?, &[])?,
                )?;
            }
            i = Number(0.0);

            while u.compare(i, u.path(this, &["_keys", "length"])?, Comparison::Less) {
                u.iteration()?;
                if (u.equals(
                    u.get(u.at(u.get(this, "_keys")?, i)?, "group_id")?,
                    Number(0.0),
                )) && (u.truth(u.path(this, &["settings_content", "keysLobby"])?))
                {
                    u.send(
                        u.path(this, &["settings_content", "keysLobby", "dataProvider"])?,
                        "push",
                        &[u.at(u.get(this, "_keys")?, i)?],
                    )?;
                } else if (u.equals(
                    u.get(u.at(u.get(this, "_keys")?, i)?, "group_id")?,
                    Number(1.0),
                )) && (u.truth(u.path(this, &["settings_content", "keysChat"])?))
                {
                    u.send(
                        u.path(this, &["settings_content", "keysChat", "dataProvider"])?,
                        "push",
                        &[u.at(u.get(this, "_keys")?, i)?],
                    )?;
                } else if u.truth(u.path(this, &["settings_content", "keysGame"])?) {
                    u.send(
                        u.path(this, &["settings_content", "keysGame", "dataProvider"])?,
                        "push",
                        &[u.at(u.get(this, "_keys")?, i)?],
                    )?;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            if u.truth(u.path(this, &["settings_content", "keysChat"])?) {
                u.set(
                    u.path(this, &["settings_content", "keysChat"])?,
                    "height",
                    Number(
                        (u.number(u.path(
                            this,
                            &["settings_content", "keysChat", "dataProvider", "length"],
                        )?)) * (u
                            .number(u.path(this, &["settings_content", "keysChat", "rowHeight"])?)),
                    ),
                )?;
            }
            if u.truth(u.path(this, &["settings_content", "keysLobby"])?) {
                u.set(
                    u.path(this, &["settings_content", "keysLobby"])?,
                    "height",
                    Number(
                        (u.number(u.path(
                            this,
                            &["settings_content", "keysLobby", "dataProvider", "length"],
                        )?)) * (u.number(
                            u.path(this, &["settings_content", "keysLobby", "rowHeight"])?,
                        )),
                    ),
                )?;
            }
            u.send(
                u.get(this, "_keysWindow")?,
                "rows",
                &[u.get(this, "_keys")?],
            )?;
            u.send(this, "layoutControls", &[])?;
        }
        Ok(Undefined)
    }

    fn on_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut control: Value;
        let mut element_index: Value;
        let mut new_value = Null;
        {
            let iteration_values = u.get(this, "_changed")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                control = key_of;
                if u.truth(u.at(u.get(this, "_changed")?, control)?) {
                    u.put(u.get(this, "_changed")?, control, Number(0.0))?;
                    if u.equals(control, u.path(this, &["_language", "menu"])?) {
                        u.send(u.get(this, "_language")?, "save", &[])?;
                    } else if u.equals(control, u.path(this, &["_crosshair", "menu"])?) {
                        u.send(u.get(this, "_crosshair")?, "save", &[])?;
                    } else if u.equals(control, u.path(this, &["_hitMarkers", "menu"])?) {
                        u.send(u.get(this, "_hitMarkers")?, "save", &[])?;
                    } else if u.equals(control, u.path(this, &["_fov", "slider"])?) {
                        u.send(u.get(this, "_fov")?, "save", &[])?;
                    } else if u.equals(control, u.path(this, &["_holdTime", "slider"])?) {
                        u.send(u.get(this, "_holdTime")?, "save", &[])?;
                    } else if !u.send(this, "aimOf", &[control])?.missing() {
                        u.send(u.send(this, "aimOf", &[control])?, "save", &[])?;
                    } else if u.compare(
                        u.send(
                            u.path(this, &["_accel", "controls"])?,
                            "indexOf",
                            &[control],
                        )?,
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ) {
                        u.send(u.get(this, "_accel")?, "save", &[])?;
                    } else if u.compare(
                        u.send(
                            u.path(this, &["_weaponView", "controls"])?,
                            "indexOf",
                            &[control],
                        )?,
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ) {
                        u.send(u.get(this, "_weaponView")?, "save", &[])?;
                    } else if (u.equals(control, u.path(this, &["_mouse", "check", "box"])?))
                        || (u.equals(control, u.path(this, &["_mouse", "slider"])?))
                    {
                        u.send(u.get(this, "_mouse")?, "save", &[])?;
                    } else if u.equals(control, u.path(this, &["_renderer", "menu"])?) {
                        u.send(u.get(this, "_renderer")?, "save", &[])?;
                    } else if u.equals(control, u.path(this, &["_microphone", "menu"])?) {
                        u.send(u.get(this, "_microphone")?, "save", &[])?;
                    } else if !u.send(this, "checkOf", &[control])?.missing() {
                        u.send(u.send(this, "checkOf", &[control])?, "save", &[])?;
                    }
                    element_index = Number(f64::from(u.int(u.send(
                        u.at(
                            u.get(this, "_element_map")?,
                            u.path(this, &["tabs", "selectedIndex"])?,
                        )?,
                        "indexOf",
                        &[u.get(control, "name")?],
                    )?)));
                    if !u.equals(element_index, Number(-1.0)) {
                        if ((u.is(control, u.class("survarium.menu.OptionSlider")?))
                            || (u.is(control, u.class("scaleform.clik.controls.OptionStepper")?)))
                            || (u.is(control, u.class("scaleform.clik.controls.DropdownMenu")?))
                        {
                            new_value = u.get(control, "selectedIndex")?;
                        } else if u.is(control, u.class("survarium.buttons.CheckBoxMultiline")?) {
                            new_value = Number(f64::from(u.int(u.send(
                                this,
                                "flip",
                                &[control, u.get(control, "selected")?],
                            )?) as u32));
                        } else if (false)
                            || (u.is(
                                control,
                                u.class("scaleform.clik.controls.ListItemRenderer")?,
                            ))
                        {
                            new_value = u.path(control, &["data", "key"])?;
                        }
                        if u.truth(u.at(
                            u.get(this, "_content_values")?,
                            u.path(this, &["tabs", "selectedIndex"])?,
                        )?) {
                            u.put(
                                u.at(
                                    u.get(this, "_content_values")?,
                                    u.path(this, &["tabs", "selectedIndex"])?,
                                )?,
                                element_index,
                                new_value,
                            )?;
                        }
                    }
                }
            }
        }
        u.set(this, "_changes", Number(0.0))?;
        u.set(u.get(this, "btn_accept")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "btn_cancel")?,
            "label",
            u.get(this, "_exitLabel")?,
        )?;
        u.send(this, "showRestart", &[])?;
        if !u.equals(u.path(this, &["tabs", "selectedIndex"])?, Number(-1.0)) {
            u.send(
                this,
                "update_values",
                &[u.path(this, &["tabs", "selectedIndex"])?],
            )?;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("accept_changes"),
                    u.path(this, &["tabs", "selectedIndex"])?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_cancel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let mut control: Value;
        let mut option: Value;
        let mut aim: Value;
        if !(u.truth(u.get(this, "_changes")?)) {
            u.send(this, "onExit", &[event])?;
        }
        {
            let iteration_values = u.get(this, "_changed")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                control = key_of;
                u.put(u.get(this, "_changed")?, control, Number(0.0))?;
            }
        }
        u.send(u.get(this, "_language")?, "revert", &[])?;
        {
            let iteration_values = u.send(this, "checkOptions", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                option = u.at(iteration_values, key_of)?;
                u.send(option, "revert", &[])?;
            }
        }
        u.send(u.get(this, "_crosshair")?, "revert", &[])?;
        u.send(u.get(this, "_hitMarkers")?, "revert", &[])?;
        u.send(u.get(this, "_mouse")?, "revert", &[])?;
        u.send(u.get(this, "_fov")?, "revert", &[])?;
        u.send(u.get(this, "_holdTime")?, "revert", &[])?;
        {
            let iteration_values = u.get(this, "_aims")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                aim = u.at(iteration_values, key_of)?;
                u.send(aim, "revert", &[])?;
            }
        }
        u.send(u.get(this, "_accel")?, "revert", &[])?;
        u.send(u.get(this, "_weaponView")?, "revert", &[])?;
        u.send(u.get(this, "_renderer")?, "revert", &[])?;
        u.send(u.get(this, "_microphone")?, "revert", &[])?;
        u.set(u.get(this, "btn_accept")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "btn_cancel")?,
            "label",
            u.get(this, "_exitLabel")?,
        )?;
        u.set(this, "_changes", Number(0.0))?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("cancel_changes"),
                u.path(this, &["tabs", "selectedIndex"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_exit(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.at(u.get(this, "parent")?, u.text("action_select"))?,
            "visible",
            Flag(true),
        )?;
        u.send(this, "hide", &[])?;
        Ok(Undefined)
    }

    fn config_ui_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.truth(u.path(outer, &["$this", "_fov", "slider", "visible"])?) {
                u.path(outer, &["$this", "_fov", "slider", "selectedIndex"])?
            } else {
                Number(65.0)
            },
        )))
    }

    fn config_ui_callback_2(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.get(u.get(outer, "$this")?, "btn_accept")
    }

    fn config_ui_callback_3(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(u.get(outer, "$this")?, "weaponViewChanged", &[Null])?;
        Ok(Undefined)
    }

    fn config_ui_callback_4(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.get(u.get(outer, "$this")?, "btn_cancel")
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);

        let mut option: Value;
        let mut aim_slider: Value;
        let mut accel_control: Value;
        let mut weapon_control: Value;

        u.set(u.get(this, "btn_accept")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "btn_cancel")?,
            "label",
            u.get(this, "_exitLabel")?,
        )?;
        let g = u.path(this, &["bottomContainer", "graphics"])?;
        u.send(g, "beginFill", &[Number(0.0), Number(0.7)])?;
        u.send(
            g,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                Number(
                    (u.number(u.path(this, &["bottomContainer", "width"])?))
                        / (u.number(u.path(this, &["bottomContainer", "scaleX"])?)),
                ),
                Number(
                    (u.number(u.path(this, &["bottomContainer", "height"])?))
                        / (u.number(u.path(this, &["bottomContainer", "scaleY"])?)),
                ),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            u.path(this, &["bottomContainer", "tiledSprite"])?,
            "setTile",
            &[u.construct(u.class("HintLinePattern")?, &[])?],
        )?;
        u.put(
            u.get(this, "_labels_map")?,
            Number(0.0),
            u.list(&[
                u.text("s_friends"),
                u.text("s_cross"),
                u.text("s_chat"),
                u.text("s_minimap"),
                u.text("s_minimap_position"),
                u.text("s_quest_propgress"),
            ]),
        )?;
        u.put(
            u.get(this, "_labels_map")?,
            Number(1.0),
            u.list(&[
                u.text("s_lobby"),
                u.text("s_chat_keys"),
                u.text("s_game"),
                u.text("button_default_controls"),
            ]),
        )?;
        u.put(
            u.get(this, "_labels_map")?,
            Number(2.0),
            u.list(&[
                u.text("graphic"),
                u.text("button_default_video"),
                u.text("button_optimal_video"),
                u.text("adjust_gamma"),
            ]),
        )?;
        u.put(
            u.get(this, "_labels_map")?,
            Number(3.0),
            u.list(&[u.text("s_sound_volume"), u.text("s_voice_chat")]),
        )?;
        u.set(this, "_changes", Number(0.0))?;
        u.send(
            u.get(this, "btn_close")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onExit")?],
        )?;
        u.send(
            u.get(this, "btn_cancel")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onCancel")?],
        )?;
        u.send(
            u.get(this, "btn_accept")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onAccept")?],
        )?;
        u.put(
            u.get(this, "_element_map")?,
            Number(0.0),
            u.list(&[
                u.text("_setter_invite"),
                u.text("_setter_message"),
                u.text("_set_censure"),
                u.text("_only_friends"),
                u.text("_no_in_batle"),
                u.text("_hide_spam"),
                u.text("theCross"),
                u.text("_setter_static_cross"),
                u.text("_setter_static_minimap"),
                u.text("_setter_static_minimap_position"),
                u.text("_setter_static_show_quests"),
                u.text("_slider_quest_alpha"),
                u.text("_setter_static_use_seed"),
                u.text("_upload_speed"),
                u.text("_setter_kill_cross"),
                u.text("_setter_static_allow_statistics"),
            ]),
        )?;
        u.put(
            u.get(this, "_element_map")?,
            Number(1.0),
            u.list(&[
                u.text("_setter_inverse_mouse"),
                u.text("_slider_mouse_sens"),
                u.text("_default_button"),
                u.text("keysLobby"),
                u.text("keysChat"),
                u.text("keysGame"),
            ]),
        )?;
        u.put(
            u.get(this, "_element_map")?,
            Number(2.0),
            u.list(&[
                u.text("_select_monitor"),
                u.text("_fscr_resolution"),
                u.text("_fullscreen"),
                u.text("_vsync"),
                u.text("_antialias"),
                u.text("_filtering"),
                u.text("gamma_option"),
                u.text(""),
                u.text("_overall_graphics"),
                u.text("_texture_q"),
                u.text("_geometry_q"),
                u.text("_shadow_q"),
                u.text("_lighting_q"),
                u.text("_water_q"),
                u.text("_decorations"),
                u.text("_post_process"),
                u.text("_ao_q"),
                u.text("_particples_q"),
                u.text("_motion_blur"),
                u.text("_distance_detail"),
            ]),
        )?;
        u.put(
            u.get(this, "_element_map")?,
            Number(3.0),
            u.list(&[
                u.text("_total_volume"),
                u.text("_game_volume"),
                u.text("_sound_volume"),
                u.text("_sound_сhat"),
                u.text("_use_mik"),
                u.text("_mic_sens"),
                u.text("_ptt"),
            ]),
        )?;
        u.set(
            this,
            "_hudGroup",
            u.construct(
                u.class("SrpCheckGroup")?,
                &[
                    u.get(this, "settings_content")?,
                    u.path(this, &["settings_content", "s_friends"])?,
                    u.get(u.class("survarium.menu.Settings")?, "HUD_OPTIONS")?,
                ],
            )?,
        )?;
        u.set(
            this,
            "_tankAutostart",
            u.construct(
                u.class("SrpCheckOption")?,
                &[
                    u.get(this, "settings_content")?,
                    u.text("srp_tank_autostart"),
                    Number(0.0),
                    Number(0.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "_perfReadout",
            u.construct(
                u.class("SrpCheckOption")?,
                &[
                    u.get(this, "settings_content")?,
                    u.text("srp_perf_readout"),
                    Number(0.0),
                    Number(0.0),
                    Number(3.0),
                ],
            )?,
        )?;
        {
            let iteration_values = u.send(this, "checkOptions", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                option = u.at(iteration_values, key_of)?;
                u.put(u.get(this, "_changed")?, u.get(option, "box")?, Number(0.0))?;
                u.send(
                    u.get(option, "box")?,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "SELECT")?,
                        u.get(this, "onCheckSelect")?,
                    ],
                )?;
            }
        }
        u.set(
            this,
            "_crosshair",
            u.construct(
                u.class("SrpCrosshairChoice")?,
                &[u.get(this, "settings_content")?],
            )?,
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_crosshair", "menu"])?,
            Number(0.0),
        )?;
        u.send(
            u.path(this, &["_crosshair", "menu"])?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "onCrosshairPick")?],
        )?;
        u.set(
            this,
            "_hitMarkers",
            u.construct(
                u.class("SrpHitMarkerChoice")?,
                &[u.get(this, "settings_content")?],
            )?,
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_hitMarkers", "menu"])?,
            Number(0.0),
        )?;
        u.send(
            u.path(this, &["_hitMarkers", "menu"])?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "hitMarkersChanged")?],
        )?;
        u.set(
            this,
            "_mouse",
            u.construct(
                u.class("SrpMouseVertical")?,
                &[u.get(this, "settings_content")?],
            )?,
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_mouse", "check", "box"])?,
            Number(0.0),
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_mouse", "slider"])?,
            Number(0.0),
        )?;
        u.set(
            this,
            "_fov",
            u.construct(
                u.class("SrpFieldOfView")?,
                &[u.get(this, "settings_content")?],
            )?,
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_fov", "slider"])?,
            Number(0.0),
        )?;
        u.send(
            u.path(this, &["_fov", "slider"])?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "fovChanged")?],
        )?;
        u.set(
            this,
            "_holdTime",
            u.construct(u.class("SrpHoldTime")?, &[u.get(this, "settings_content")?])?,
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_holdTime", "slider"])?,
            Number(0.0),
        )?;
        u.send(
            u.path(this, &["_holdTime", "slider"])?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "holdTimeChanged")?],
        )?;
        u.set(
            this,
            "_aims",
            u.list(&[
                u.construct(
                    u.class("SrpMouseSlider")?,
                    &[
                        u.get(this, "settings_content")?,
                        u.text("srp_mouse_aim"),
                        Number(0.05),
                        u.get(u.class("SrpMouseSlider")?, "times")?,
                    ],
                )?,
                u.construct(
                    u.class("SrpMouseSlider")?,
                    &[
                        u.get(this, "settings_content")?,
                        u.text("srp_mouse_scope"),
                        Number(0.05),
                        u.get(u.class("SrpMouseSlider")?, "times")?,
                    ],
                )?,
            ]),
        )?;
        {
            let iteration_values = u.get(this, "_aims")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                aim_slider = u.at(iteration_values, key_of)?;
                u.put(
                    u.get(this, "_changed")?,
                    u.get(aim_slider, "slider")?,
                    Number(0.0),
                )?;
                u.send(
                    u.get(aim_slider, "slider")?,
                    "addEventListener",
                    &[u.text("clikIndexChange"), u.get(this, "aimChanged")?],
                )?;
            }
        }
        u.set(
            this,
            "_accel",
            u.construct(u.class("SrpAccel")?, &[u.get(this, "settings_content")?])?,
        )?;
        {
            let iteration_values = u.path(this, &["_accel", "controls"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                accel_control = u.at(iteration_values, key_of)?;
                u.put(u.get(this, "_changed")?, accel_control, Number(0.0))?;
                u.send(
                    accel_control,
                    "addEventListener",
                    &[u.text("clikIndexChange"), u.get(this, "accelChanged")?],
                )?;
            }
        }
        u.set(
            this,
            "_weaponView",
            u.construct(
                u.class("SrpWeaponView")?,
                &[u.get(this, "settings_content")?],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "_weaponView")?])?;
        u.set(
            u.get(this, "_weaponView")?,
            "worldFov",
            u.bind(scope, config_ui_callback),
        )?;
        u.set(
            u.get(this, "_weaponView")?,
            "applyFrom",
            u.bind(scope, config_ui_callback_2),
        )?;
        u.set(
            u.get(this, "_weaponView")?,
            "applied",
            u.bind(scope, config_ui_callback_3),
        )?;
        u.set(
            u.get(this, "_weaponView")?,
            "closeFrom",
            u.bind(scope, config_ui_callback_4),
        )?;
        {
            let iteration_values = u.path(this, &["_weaponView", "controls"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                weapon_control = u.at(iteration_values, key_of)?;
                u.put(u.get(this, "_changed")?, weapon_control, Number(0.0))?;
                u.send(
                    weapon_control,
                    "addEventListener",
                    &[
                        if u.equals(weapon_control, u.path(this, &["_weaponView", "box"])?) {
                            u.get(u.class("Event")?, "SELECT")?
                        } else {
                            u.text("clikIndexChange")
                        },
                        u.get(this, "weaponViewChanged")?,
                    ],
                )?;
            }
        }
        u.set(
            this,
            "_micTest",
            u.construct(u.class("SrpMicTest")?, &[u.get(this, "settings_content")?])?,
        )?;
        u.set(
            this,
            "_microphone",
            u.construct(
                u.class("SrpMicrophone")?,
                &[u.get(this, "settings_content")?],
            )?,
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_microphone", "menu"])?,
            Number(0.0),
        )?;
        u.send(
            u.path(this, &["_microphone", "menu"])?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "microphoneChanged")?],
        )?;
        u.send(
            u.path(this, &["_mouse", "check", "box"])?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "SELECT")?,
                u.get(this, "mouseChanged")?,
            ],
        )?;
        u.send(
            u.path(this, &["_mouse", "slider"])?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "mouseChanged")?],
        )?;
        u.set(
            this,
            "_renderer",
            u.construct(
                u.class("SrpRendererChoice")?,
                &[u.get(this, "settings_content")?],
            )?,
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_renderer", "menu"])?,
            Number(0.0),
        )?;
        u.send(
            u.get(this, "_renderer")?,
            "listen",
            &[u.get(this, "rendererChanged")?],
        )?;
        u.set(
            this,
            "_language",
            u.construct(
                u.class("SrpLanguage")?,
                &[
                    u.get(this, "settings_content")?,
                    u.path(this, &["settings_content", "s_friends"])?,
                ],
            )?,
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_language", "menu"])?,
            Number(0.0),
        )?;
        u.send(
            u.path(this, &["_language", "menu"])?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "languageChanged")?],
        )?;
        let format = u.send(
            u.class("SrpLanguage")?,
            "noteFormat",
            &[u.get(this, "settings_content")?],
        )?;
        u.set(
            format,
            "align",
            u.get(u.class("TextFormatAlign")?, "RIGHT")?,
        )?;
        let left = Number(u.number(u.plus(
            u.path(this, &["bottomContainer", "x"])?,
            u.get(u.class("survarium.menu.Settings")?, "RESTART_GAP")?,
        )));
        u.set(
            this,
            "_restartNote",
            u.send(
                u.class("SrpLanguage")?,
                "text",
                &[
                    format,
                    Number(
                        ((u.number(u.path(this, &["btn_accept", "x"])?))
                            - (u.number(
                                u.get(u.class("survarium.menu.Settings")?, "RESTART_GAP")?,
                            )))
                            - (u.number(left)),
                    ),
                    Number(0.0),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "_restartNote")?,
            "name",
            u.text("_srp_restart_note"),
        )?;
        u.set(
            u.get(this, "_restartNote")?,
            "wordWrap",
            u.set(u.get(this, "_restartNote")?, "multiline", Flag(true))?,
        )?;
        u.set(u.get(this, "_restartNote")?, "alpha", Number(0.7))?;
        u.set(u.get(this, "_restartNote")?, "x", left)?;
        u.set(u.get(this, "_restartNote")?, "visible", Flag(false))?;
        u.send(
            this,
            "addChildAt",
            &[
                u.get(this, "_restartNote")?,
                u.send(this, "getChildIndex", &[u.get(this, "btn_accept")?])?,
            ],
        )?;
        u.set(
            this,
            "_keysWindow",
            u.construct(
                u.class("SrpKeysWindow")?,
                &[u.get(this, "settings_content")?],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "_keysWindow")?])?;
        u.set(
            u.get(this, "_keysWindow")?,
            "holdTime",
            u.path(this, &["_holdTime", "slider"])?,
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.get(this, "_keysWindow")?,
            Number(0.0),
        )?;
        u.send(
            u.get(this, "tabs")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "takeAction")?],
        )?;
        Ok(Undefined)
    }

    fn create_content(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let settings = Value::arg(args, 0);
        let mut aim: Value;
        let mut key: Value;

        let mut control: Value;
        let mut setting: Value;
        let mut items: Value;
        let mut j: Value;
        let mut source: Value;
        let mut field: Value;

        let mut option_name: Value;
        let mut option: Value;

        u.send(u.get(this, "_hudGroup")?, "place", &[])?;
        u.send(u.get(this, "_tankAutostart")?, "place", &[])?;
        u.send(u.get(this, "_perfReadout")?, "place", &[])?;
        u.send(u.get(this, "_mouse")?, "place", &[])?;
        u.send(u.get(this, "_fov")?, "place", &[])?;
        u.send(u.get(this, "_holdTime")?, "place", &[])?;
        {
            let iteration_values = u.get(this, "_aims")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                aim = u.at(iteration_values, key_of)?;
                u.send(aim, "place", &[])?;
            }
        }
        u.send(u.get(this, "_accel")?, "place", &[])?;
        if (u.equals(
            u.path(this, &["settings_content", "currentFrame"])?,
            u.plus(
                u.get(u.class("survarium.menu.Settings")?, "KEYS_TAB")?,
                Number(1.0),
            ),
        )) && (u.truth(u.path(this, &["settings_content", "button_default_controls"])?))
        {
            u.send(
                u.path(this, &["settings_content", "button_default_controls"])?,
                "addEventListener",
                &[
                    u.text("buttonClick"),
                    u.get(this, "controlsDefault")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        u.send(u.get(this, "_weaponView")?, "place", &[])?;
        u.send(u.get(this, "_micTest")?, "place", &[])?;
        u.send(u.get(this, "_keysWindow")?, "place", &[])?;
        u.send(u.get(this, "_microphone")?, "place", &[])?;
        u.send(u.class("SrpDistanceDetail")?, "apply", &[this])?;
        u.send(u.get(this, "_renderer")?, "place", &[])?;
        u.send(u.get(this, "_language")?, "place", &[])?;
        if !(u.truth(settings)) {
            return Ok(Undefined);
        }
        {
            let iteration_values = u.get(this, "_elements")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = key_of;
                u.remove(u.get(this, "_elements")?, key)?;
            }
        }
        u.set(this, "_elements", u.construct(u.class("Dictionary")?, &[])?)?;
        _ = Number(f64::from(
            u.int(u.path(this, &["tabs", "selectedIndex"])?) as u32
        ));
        let mut i = Number(0.0);

        while u.compare(i, u.get(settings, "length")?, Comparison::Less) {
            u.iteration()?;
            control = u.at(
                u.get(this, "settings_content")?,
                u.at(
                    u.at(
                        u.get(this, "_element_map")?,
                        u.path(this, &["tabs", "selectedIndex"])?,
                    )?,
                    i,
                )?,
            )?;
            if u.truth(control) {
                setting = u.at(settings, i)?;
                u.put(u.get(this, "_setters")?, control, u.get(setting, "setter")?)?;
                if u.truth(setting) {
                    u.set(control, "label", u.get(setting, "label")?)?;
                }
                if (u.truth(u.get(setting, "dataProvider")?))
                    && ((!(u.is(u.get(setting, "dataProvider")?, u.class("Array")?)))
                        || ((u.is(u.get(setting, "dataProvider")?, u.class("Array")?))
                            && (u.truth(u.path(setting, &["dataProvider", "length"])?))))
                {
                    if u.is(control, u.class("survarium.menu.OptionSlider")?) {
                        u.set(control, "dataProvider", u.get(setting, "dataProvider")?)?;
                    } else {
                        items = u.construct(u.class("Array")?, &[])?;
                        j = Number(0.0);

                        while u.compare(
                            j,
                            u.path(setting, &["dataProvider", "length"])?,
                            Comparison::Less,
                        ) {
                            u.iteration()?;
                            if !(u.is(
                                u.at(u.get(setting, "dataProvider")?, j)?,
                                u.class("String")?,
                            )) {
                                u.put(items, j, u.construct(u.class("Object")?, &[])?)?;
                                source = u.at(u.get(setting, "dataProvider")?, j)?;
                                {
                                    let iteration_values = source;
                                    for key_of in u.keys(iteration_values)? {
                                        u.iteration()?;
                                        field = u.coerce(key_of, Kind::String);
                                        u.put(u.at(items, j)?, field, u.at(source, field)?)?;
                                    }
                                }
                            } else {
                                u.put(items, j, u.at(u.get(setting, "dataProvider")?, j)?)?;
                            }
                            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                        }
                        if u.is(control, u.class("scaleform.clik.controls.DropdownMenu")?) {
                            u.set(
                                control,
                                "enabled",
                                Flag(u.compare(
                                    u.get(items, "length")?,
                                    Number(1.0),
                                    Comparison::Greater,
                                )),
                            )?;
                        }
                        u.set(
                            control,
                            "dataProvider",
                            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[items])?,
                        )?;
                    }
                } else if (u.truth(setting)) && (u.truth(u.get(setting, "data")?)) {
                    u.set(control, "data", u.get(setting, "data")?)?;
                }
                if u.is(control, u.class("scaleform.clik.controls.DropdownMenu")?) {
                    u.send(
                        control,
                        "addEventListener",
                        &[
                            u.text("listIndexChange"),
                            u.get(this, "someOneChangedIndex")?,
                        ],
                    )?;
                } else if u.is(control, u.class("scaleform.clik.controls.TileList")?) {
                    u.send(
                        control,
                        "addEventListener",
                        &[
                            u.get(u.class("Event")?, "CHANGE")?,
                            u.get(this, "someOneChangedData")?,
                        ],
                    )?;
                } else if (u.is(control, u.class("survarium.menu.OptionSlider")?))
                    || (u.is(control, u.class("scaleform.clik.controls.OptionStepper")?))
                {
                    u.send(
                        control,
                        "addEventListener",
                        &[
                            u.text("clikIndexChange"),
                            u.get(this, "someOneChangedIndex")?,
                        ],
                    )?;
                } else if u.is(control, u.class("survarium.buttons.CheckBoxMultiline")?) {
                    u.send(
                        control,
                        "addEventListener",
                        &[
                            u.get(u.class("Event")?, "SELECT")?,
                            u.get(this, "someOneSelected")?,
                        ],
                    )?;
                }
                if u.is(control, u.class("scaleform.clik.core.UIComponent")?) {
                    u.send(control, "invalidateData", &[])?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let live = u.list(&[
            u.text("_no_in_batle"),
            u.text("_hide_spam"),
            u.text("_use_mik"),
        ]);
        {
            let iteration_values = live;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                option_name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                option = u.cast(
                    u.at(u.get(this, "settings_content")?, option_name)?,
                    u.class("scaleform.clik.core.UIComponent")?,
                );
                if u.truth(option) {
                    u.set(option, "enabled", Flag(true))?;
                }
            }
        }
        let ptt = u.cast(
            u.at(u.get(this, "settings_content")?, u.text("_ptt"))?,
            u.class("DisplayObject")?,
        );
        if u.truth(ptt) {
            u.set(ptt, "visible", Flag(false))?;
        }
        let sensitivity = u.cast(
            u.at(u.get(this, "settings_content")?, u.text("_mic_sens"))?,
            u.class("DisplayObject")?,
        );
        if u.truth(sensitivity) {
            u.set(sensitivity, "visible", Flag(false))?;
        }
        u.send(
            u.class("SrpVideoTab")?,
            "finish",
            &[this, u.get(this, "_renderer")?],
        )?;
        u.send(u.class("SrpDistanceDetail")?, "finish", &[this])?;
        u.send(this, "placePerfReadout", &[])?;
        u.send(u.get(this, "_hitMarkers")?, "place", &[])?;
        u.send(u.get(this, "_crosshair")?, "place", &[])?;
        u.send(this, "applyHudTexts", &[])?;
        u.send(this, "layoutGameplay", &[])?;
        u.send(u.get(this, "_mouse")?, "bind", &[])?;
        u.send(this, "layoutControls", &[])?;
        u.send(this, "layoutVoice", &[])?;
        Ok(Undefined)
    }

    fn layout_voice(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let c = u.get(this, "settings_content")?;
        let sensitivity = if u.equals(u.get(c, "currentFrame")?, Number(4.0)) {
            u.cast(
                u.at(c, u.text("_mic_sens"))?,
                u.class("survarium.menu.OptionSlider")?,
            )
        } else {
            Null
        };
        if !(u.truth(sensitivity)) {
            return Ok(Undefined);
        }
        let mut top = Number(u.number(u.plus(
            u.get(sensitivity, "y")?,
            u.path(sensitivity, &["textField", "y"])?,
        )));
        if u.truth(u.path(this, &["_microphone", "menu", "visible"])?) {
            top = Number(u.number(u.plus(
                u.get(u.class("survarium.menu.Settings")?, "VOICE_GAP")?,
                u.send(
                    u.get(this, "_microphone")?,
                    "layout",
                    &[
                        u.get(sensitivity, "textField")?,
                        u.get(sensitivity, "x")?,
                        top,
                        Number(
                            (u.number(u.path(sensitivity, &["slider", "y"])?))
                                - (u.number(u.path(sensitivity, &["textField", "y"])?)),
                        ),
                        Number(
                            (u.number(u.get(u.send(sensitivity, "getBounds", &[c])?, "right")?))
                                - (u.number(u.get(sensitivity, "x")?)),
                        ),
                    ],
                )?,
            )));
        }
        u.send(u.get(this, "_micTest")?, "layout", &[top])?;
        Ok(Undefined)
    }

    fn some_one_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let element_index: Value;
        if (u.truth(u.at(u.get(this, "_setters")?, u.get(event, "target")?)?))
            && (!(u.truth(u.get(this, "_ignoreChange")?)))
        {
            u.set(
                u.get(event, "target")?,
                "selected",
                u.send(
                    this,
                    "flip",
                    &[
                        u.get(event, "target")?,
                        u.call(
                            u.at(u.get(this, "_setters")?, u.get(event, "target")?)?,
                            &[u.send(
                                this,
                                "flip",
                                &[
                                    u.get(event, "target")?,
                                    u.path(event, &["target", "selected"])?,
                                ],
                            )?],
                        )?,
                    ],
                )?,
            )?;
            element_index = Number(f64::from(u.int(u.send(
                u.at(
                    u.get(this, "_element_map")?,
                    u.path(this, &["tabs", "selectedIndex"])?,
                )?,
                "indexOf",
                &[u.path(event, &["target", "name"])?],
            )?)));
            u.put(
                u.at(
                    u.get(this, "_content_values")?,
                    u.path(this, &["tabs", "selectedIndex"])?,
                )?,
                element_index,
                u.path(event, &["target", "selectedIndex"])?,
            )?;
        }
        if !u.equals(
            u.send(
                this,
                "flip",
                &[
                    u.get(event, "target")?,
                    u.path(event, &["target", "selected"])?,
                ],
            )?,
            Flag(u.truth(u.at(u.get(this, "_elements")?, u.get(event, "target")?)?)),
        ) {
            if !u.equals(
                u.at(u.get(this, "_changed")?, u.get(event, "target")?)?,
                Number(1.0),
            ) {
                u.put(
                    u.get(this, "_changed")?,
                    u.get(event, "target")?,
                    Number(1.0),
                )?;
                u.set(
                    this,
                    "_changes",
                    u.plus(u.get(this, "_changes")?, Number(1.0)),
                )?;
            }
        } else if !u.equals(
            u.at(u.get(this, "_changed")?, u.get(event, "target")?)?,
            Number(0.0),
        ) {
            u.put(
                u.get(this, "_changed")?,
                u.get(event, "target")?,
                Number(0.0),
            )?;
            u.set(
                this,
                "_changes",
                Number((u.number(u.get(this, "_changes")?)) - (1.0)),
            )?;
        }
        u.send(this, "checkButtons", &[])?;
        Ok(Undefined)
    }

    fn some_one_changed_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let element_index: Value;
        if (u.truth(u.at(u.get(this, "_setters")?, u.get(event, "target")?)?))
            && (!(u.truth(u.get(this, "_ignoreChange")?)))
        {
            u.set(
                u.get(event, "target")?,
                "selectedIndex",
                u.call(
                    u.at(u.get(this, "_setters")?, u.get(event, "target")?)?,
                    &[u.path(event, &["target", "selectedIndex"])?],
                )?,
            )?;
            element_index = Number(f64::from(u.int(u.send(
                u.at(
                    u.get(this, "_element_map")?,
                    u.path(this, &["tabs", "selectedIndex"])?,
                )?,
                "indexOf",
                &[u.path(event, &["target", "name"])?],
            )?)));
            u.put(
                u.at(
                    u.get(this, "_content_values")?,
                    u.path(this, &["tabs", "selectedIndex"])?,
                )?,
                element_index,
                u.path(event, &["target", "selectedIndex"])?,
            )?;
            if (u.equals(
                u.get(event, "target")?,
                u.at(
                    u.get(this, "settings_content")?,
                    u.text("_overall_graphics"),
                )?,
            )) && (u.truth(u.at(u.get(this, "settings_content")?, u.text("_distance_detail"))?))
            {
                u.send(
                    u.at(u.get(this, "settings_content")?, u.text("_distance_detail"))?,
                    "validateNow",
                    &[],
                )?;
                u.send(
                    u.path(this, &["_renderer", "occlusion"])?,
                    "applyPreset",
                    &[u.path(event, &["target", "selectedIndex"])?],
                )?;
            }
        }
        if !u.equals(
            u.path(event, &["target", "selectedIndex"])?,
            u.at(u.get(this, "_elements")?, u.get(event, "target")?)?,
        ) {
            if !u.equals(
                u.at(u.get(this, "_changed")?, u.get(event, "target")?)?,
                Number(1.0),
            ) {
                u.put(
                    u.get(this, "_changed")?,
                    u.get(event, "target")?,
                    Number(1.0),
                )?;
                u.set(
                    this,
                    "_changes",
                    u.plus(u.get(this, "_changes")?, Number(1.0)),
                )?;
            }
        } else if !u.equals(
            u.at(u.get(this, "_changed")?, u.get(event, "target")?)?,
            Number(0.0),
        ) {
            u.put(
                u.get(this, "_changed")?,
                u.get(event, "target")?,
                Number(0.0),
            )?;
            u.set(
                this,
                "_changes",
                Number((u.number(u.get(this, "_changes")?)) - (1.0)),
            )?;
        }
        u.send(this, "checkButtons", &[])?;
        Ok(Undefined)
    }

    fn some_one_changed_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (u.truth(u.at(u.get(this, "_setters")?, u.get(event, "target")?)?))
            && (!(u.truth(u.get(this, "_ignoreChange")?)))
        {
            u.set(
                u.path(event, &["target", "data"])?,
                "key",
                u.call(
                    u.at(u.get(this, "_setters")?, u.get(event, "target")?)?,
                    &[Number(f64::from(
                        u.int(u.path(event, &["target", "data", "key"])?) as u32,
                    ))],
                )?,
            )?;
        }
        if (!u.equals(
            u.path(event, &["target", "data", "key"])?,
            u.path(event, &["target", "data", "defKey"])?,
        )) || (!u.equals(
            u.path(event, &["target", "data", "toggle"])?,
            u.path(event, &["target", "data", "defToggle"])?,
        )) {
            if !u.equals(
                u.at(u.get(this, "_changed")?, u.get(event, "target")?)?,
                Number(1.0),
            ) {
                u.put(
                    u.get(this, "_changed")?,
                    u.get(event, "target")?,
                    Number(1.0),
                )?;
                u.set(
                    this,
                    "_changes",
                    u.plus(u.get(this, "_changes")?, Number(1.0)),
                )?;
            }
        } else if !u.equals(
            u.at(u.get(this, "_changed")?, u.get(event, "target")?)?,
            Number(0.0),
        ) {
            u.put(
                u.get(this, "_changed")?,
                u.get(event, "target")?,
                Number(0.0),
            )?;
            u.set(
                this,
                "_changes",
                Number((u.number(u.get(this, "_changes")?)) - (1.0)),
            )?;
        }
        u.send(this, "checkButtons", &[])?;
        Ok(Undefined)
    }

    fn language_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "listChanged",
            &[
                u.path(this, &["_language", "menu"])?,
                u.path(this, &["_language", "pending"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn close_panel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = u.send(u.get(this, "_keysWindow")?, "close", &[])?;
                if u.truth(test) {
                    test
                } else {
                    u.send(u.get(this, "_weaponView")?, "close", &[])?
                }
            };
            if u.truth(test) {
                test
            } else {
                u.send(u.get(this, "_renderer")?, "close", &[])?
            }
        })))
    }

    fn renderer_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "listChanged",
            &[
                u.path(this, &["_renderer", "menu"])?,
                u.path(this, &["_renderer", "pending"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn microphone_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "listChanged",
            &[
                u.path(this, &["_microphone", "menu"])?,
                u.path(this, &["_microphone", "pending"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn fov_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "listChanged",
            &[
                u.path(this, &["_fov", "slider"])?,
                u.path(this, &["_fov", "pending"])?,
            ],
        )?;
        u.send(u.get(this, "_weaponView")?, "refresh", &[])?;
        Ok(Undefined)
    }

    fn hold_time_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "listChanged",
            &[
                u.path(this, &["_holdTime", "slider"])?,
                u.path(this, &["_holdTime", "pending"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn aim_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut aim: Value;
        {
            let iteration_values = u.get(this, "_aims")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                aim = u.at(iteration_values, key_of)?;
                u.send(
                    this,
                    "listChanged",
                    &[u.get(aim, "slider")?, u.get(aim, "pending")?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn aim_named(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let mut aim: Value;
        {
            let iteration_values = u.get(this, "_aims")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                aim = u.at(iteration_values, key_of)?;
                if u.equals(u.get(aim, "name")?, name) {
                    return Ok(aim);
                }
            }
        }
        Ok(Null)
    }

    fn aim_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let mut aim: Value;
        {
            let iteration_values = u.get(this, "_aims")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                aim = u.at(iteration_values, key_of)?;
                if u.equals(u.get(aim, "slider")?, control) {
                    return Ok(aim);
                }
            }
        }
        Ok(Null)
    }

    fn accel_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut control: Value;
        {
            let iteration_values = u.path(this, &["_accel", "controls"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                control = u.at(iteration_values, key_of)?;
                u.send(
                    this,
                    "listChanged",
                    &[
                        control,
                        u.send(u.get(this, "_accel")?, "pending", &[control])?,
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn controls_default(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut aim: Value;
        u.send(u.get(this, "_holdTime")?, "toDefault", &[])?;
        {
            let iteration_values = u.get(this, "_aims")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                aim = u.at(iteration_values, key_of)?;
                u.send(aim, "toDefault", &[])?;
            }
        }
        u.send(u.get(this, "_accel")?, "toDefault", &[])?;
        u.send(this, "holdTimeChanged", &[Null])?;
        u.send(this, "aimChanged", &[Null])?;
        u.send(this, "accelChanged", &[Null])?;
        Ok(Undefined)
    }

    fn weapon_view_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut control: Value;
        {
            let iteration_values = u.path(this, &["_weaponView", "controls"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                control = u.at(iteration_values, key_of)?;
                u.send(
                    this,
                    "listChanged",
                    &[
                        control,
                        u.send(u.get(this, "_weaponView")?, "pending", &[control])?,
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn list_changed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let menu = Value::arg(args, 0);
        let pending = Flag(u.truth(Value::arg(args, 1)));
        if u.truth(pending) {
            if !u.equals(u.at(u.get(this, "_changed")?, menu)?, Number(1.0)) {
                u.put(u.get(this, "_changed")?, menu, Number(1.0))?;
                u.set(
                    this,
                    "_changes",
                    u.plus(u.get(this, "_changes")?, Number(1.0)),
                )?;
            }
        } else if u.equals(u.at(u.get(this, "_changed")?, menu)?, Number(1.0)) {
            u.put(u.get(this, "_changed")?, menu, Number(0.0))?;
            u.set(
                this,
                "_changes",
                Number((u.number(u.get(this, "_changes")?)) - (1.0)),
            )?;
        }
        u.send(this, "checkButtons", &[])?;
        Ok(Undefined)
    }

    fn layout_gameplay(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut option: Value;
        let mut map_option: Value;

        let mut list: Value;

        let c = u.get(this, "settings_content")?;
        if !u.equals(u.get(c, "currentFrame")?, Number(1.0)) {
            if !u.get(c, "bottomContainer")?.missing() {
                u.set(u.get(c, "bottomContainer")?, "visible", Flag(true))?;
            }
            return Ok(Undefined);
        }
        let mut space = u.get(this, "_gameplaySpacing")?;
        if space.missing() {
            space = u.record(&[
                (
                    "leftFirst",
                    Number(
                        (u.number(u.path(c, &["_setter_invite", "y"])?))
                            - (u.number(u.path(c, &["s_friends", "y"])?)),
                    ),
                ),
                (
                    "step",
                    Number(
                        (u.number(u.path(c, &["_setter_message", "y"])?))
                            - (u.number(u.path(c, &["_setter_invite", "y"])?)),
                    ),
                ),
                (
                    "rightFirst",
                    Number(
                        (u.number(u.path(c, &["_setter_static_cross", "y"])?))
                            - (u.number(u.path(c, &["s_cross", "y"])?)),
                    ),
                ),
                (
                    "gap",
                    Number(
                        (u.number(u.path(c, &["s_quest_propgress", "y"])?))
                            - (u.number(u.path(c, &["_setter_static_minimap_position", "y"])?)),
                    ),
                ),
                (
                    "dropdown",
                    Number(
                        (u.number(u.path(c, &["_setter_static_minimap_position", "y"])?))
                            - (u.number(u.path(c, &["_setter_static_minimap", "y"])?)),
                    ),
                ),
                (
                    "dropdownX",
                    Number(
                        (u.number(u.path(c, &["_setter_static_minimap_position", "x"])?))
                            - (u.number(u.path(c, &["_setter_static_minimap", "x"])?)),
                    ),
                ),
                ("top", u.path(c, &["s_friends", "y"])?),
                ("leftHeading", u.path(c, &["s_friends", "x"])?),
                ("leftControl", u.path(c, &["_setter_invite", "x"])?),
                ("rightHeading", u.path(c, &["s_cross", "x"])?),
                ("rightControl", u.path(c, &["_setter_static_cross", "x"])?),
            ]);
            u.set(this, "_gameplaySpacing", space)?;
        }
        u.send(
            u.get(this, "_language")?,
            "layout",
            &[
                u.get(c, "s_friends")?,
                u.get(space, "leftHeading")?,
                u.plus(u.get(space, "leftControl")?, u.get(space, "dropdownX")?),
                u.plus(u.path(c, &["_hide_spam", "y"])?, u.get(space, "gap")?),
                u.get(space, "leftFirst")?,
            ],
        )?;
        let tank = u.path(this, &["_tankAutostart", "box"])?;
        u.set(tank, "x", u.get(space, "leftControl")?)?;
        u.set(
            tank,
            "y",
            u.plus(
                u.path(this, &["_language", "menu", "y"])?,
                u.get(space, "step")?,
            ),
        )?;
        u.send(
            u.get(this, "_hudGroup")?,
            "layout",
            &[
                u.get(c, "s_friends")?,
                u.get(space, "rightHeading")?,
                u.get(space, "top")?,
            ],
        )?;
        let rows = u.list(&[
            u.path(this, &["_crosshair", "menu"])?,
            u.path(this, &["_hitMarkers", "menu"])?,
        ]);
        {
            let iteration_values = u.path(this, &["_hudGroup", "options"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                option = u.at(iteration_values, key_of)?;
                if u.compare(
                    u.send(
                        u.get(u.class("survarium.menu.Settings")?, "MAP_OPTIONS")?,
                        "indexOf",
                        &[u.get(option, "name")?],
                    )?,
                    Number(0.0),
                    Comparison::Less,
                ) {
                    u.send(rows, "push", &[u.get(option, "box")?])?;
                }
            }
        }
        u.send(rows, "push", &[u.get(c, "_setter_static_show_quests")?])?;
        {
            let iteration_values = u.get(u.class("survarium.menu.Settings")?, "MAP_OPTIONS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                map_option = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(
                    rows,
                    "push",
                    &[u.get(
                        u.send(u.get(this, "_hudGroup")?, "option", &[map_option])?,
                        "box",
                    )?],
                )?;
            }
        }
        u.send(
            rows,
            "push",
            &[
                u.get(c, "_setter_static_minimap")?,
                u.get(c, "_setter_static_minimap_position")?,
            ],
        )?;
        let mut y = Number(u.number(u.plus(u.get(space, "top")?, u.get(space, "rightFirst")?)));
        let mut i = Number(0.0);
        while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            list = Flag(u.is(
                u.at(rows, i)?,
                u.class("scaleform.clik.controls.DropdownMenu")?,
            ));
            if u.compare(i, Number(0.0), Comparison::Greater) {
                y = Number(u.number(u.plus(
                    y,
                    if (u.truth(list))
                        && (!(u.is(
                            u.at(rows, Number((u.number(i)) - (1.0)))?,
                            u.class("scaleform.clik.controls.DropdownMenu")?,
                        )))
                    {
                        u.get(space, "dropdown")?
                    } else {
                        u.get(space, "step")?
                    },
                )));
            }
            u.set(
                u.at(rows, i)?,
                "x",
                u.plus(
                    u.get(space, "rightControl")?,
                    if u.truth(list) {
                        u.get(space, "dropdownX")?
                    } else {
                        Number(0.0)
                    },
                ),
            )?;
            u.set(u.at(rows, i)?, "y", y)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            u.get(this, "_fov")?,
            "layout",
            &[
                u.get(c, "s_friends")?,
                u.get(space, "rightHeading")?,
                u.plus(
                    u.path(c, &["_setter_static_minimap_position", "y"])?,
                    u.get(space, "gap")?,
                ),
            ],
        )?;
        let fov_bottom = Number(u.number(u.get(
            u.send(u.path(this, &["_fov", "slider"])?, "getBounds", &[c])?,
            "bottom",
        )?));
        let window_bottom = Number(u.number(u.get(
            u.send(u.get(c, "bottomContainer")?, "getBounds", &[c])?,
            "bottom",
        )?));
        u.send(
            u.get(this, "_weaponView")?,
            "layout",
            &[
                u.get(c, "s_friends")?,
                u.get(space, "rightControl")?,
                Number(
                    ((u.number(u.plus(fov_bottom, window_bottom)))
                        - (u.number(u.path(this, &["_weaponView", "button", "height"])?)))
                        / (2.0),
                ),
            ],
        )?;
        u.set(
            u.get(c, "s_cross")?,
            "visible",
            u.set(u.get(c, "_setter_static_cross")?, "visible", Flag(false))?,
        )?;
        u.set(
            u.get(c, "s_quest_propgress")?,
            "visible",
            u.set(u.get(c, "_slider_quest_alpha")?, "visible", Flag(false))?,
        )?;
        u.set(u.get(c, "bottomContainer")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn on_crosshair_pick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(u.get(this, "_crosshair")?, "pick", &[])?;
        u.send(this, "crosshairChanged", &[event])?;
        Ok(Undefined)
    }

    fn crosshair_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "listChanged",
            &[
                u.path(this, &["_crosshair", "menu"])?,
                u.path(this, &["_crosshair", "pending"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn hit_markers_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "listChanged",
            &[
                u.path(this, &["_hitMarkers", "menu"])?,
                u.path(this, &["_hitMarkers", "pending"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn mouse_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut pair: Value;
        let pairs = u.list(&[
            u.list(&[
                u.path(this, &["_mouse", "check", "box"])?,
                u.path(this, &["_mouse", "check", "pending"])?,
            ]),
            u.list(&[
                u.path(this, &["_mouse", "slider"])?,
                u.path(this, &["_mouse", "verticalPending"])?,
            ]),
        ]);
        {
            let iteration_values = pairs;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                pair = u.at(iteration_values, key_of)?;
                if u.truth(u.at(pair, Number(1.0))?) {
                    if !u.equals(
                        u.at(u.get(this, "_changed")?, u.at(pair, Number(0.0))?)?,
                        Number(1.0),
                    ) {
                        u.put(
                            u.get(this, "_changed")?,
                            u.at(pair, Number(0.0))?,
                            Number(1.0),
                        )?;
                        u.set(
                            this,
                            "_changes",
                            u.plus(u.get(this, "_changes")?, Number(1.0)),
                        )?;
                    }
                } else if u.equals(
                    u.at(u.get(this, "_changed")?, u.at(pair, Number(0.0))?)?,
                    Number(1.0),
                ) {
                    u.put(
                        u.get(this, "_changed")?,
                        u.at(pair, Number(0.0))?,
                        Number(0.0),
                    )?;
                    u.set(
                        this,
                        "_changes",
                        Number((u.number(u.get(this, "_changes")?)) - (1.0)),
                    )?;
                }
            }
        }
        u.send(this, "checkButtons", &[])?;
        Ok(Undefined)
    }

    fn layout_controls(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut aim: Value;

        let mut list: Value;

        let c = u.get(this, "settings_content")?;
        if (!u.equals(
            u.get(c, "currentFrame")?,
            u.plus(
                u.get(u.class("survarium.menu.Settings")?, "KEYS_TAB")?,
                Number(1.0),
            ),
        )) || (u.get(c, "_slider_mouse_sens")?.missing())
        {
            return Ok(Undefined);
        }
        let mut space = u.get(this, "_controlsSpacing")?;
        if space.missing() {
            space = u.record(&[
                ("slider", u.path(c, &["_slider_mouse_sens", "y"])?),
                (
                    "box",
                    Number(
                        (u.number(u.path(c, &["_setter_inverse_mouse", "y"])?))
                            - (u.number(u.path(c, &["_slider_mouse_sens", "y"])?)),
                    ),
                ),
                ("boxX", u.path(c, &["_setter_inverse_mouse", "x"])?),
                (
                    "heading",
                    Number(
                        (u.number(u.path(c, &["s_lobby", "y"])?))
                            - (u.number(u.path(c, &["_setter_inverse_mouse", "y"])?)),
                    ),
                ),
                (
                    "list",
                    Number(
                        (u.number(u.path(c, &["keysLobby", "y"])?))
                            - (u.number(u.path(c, &["s_lobby", "y"])?)),
                    ),
                ),
                (
                    "chatList",
                    Number(
                        (u.number(u.path(c, &["keysChat", "y"])?))
                            - (u.number(u.path(c, &["s_chat_keys", "y"])?)),
                    ),
                ),
                (
                    "headingX",
                    Number(
                        (u.number(u.path(c, &["s_chat_keys", "x"])?))
                            - (u.number(u.path(c, &["keysChat", "x"])?)),
                    ),
                ),
                (
                    "bottom",
                    u.plus(
                        u.path(c, &["keysGame", "y"])?,
                        u.path(c, &["keysGame", "height"])?,
                    ),
                ),
                (
                    "sliderTop",
                    Number(
                        (u.number(u.path(c, &["_slider_mouse_sens", "y"])?))
                            - (u.number(u.get(
                                u.send(u.get(c, "_slider_mouse_sens")?, "getBounds", &[c])?,
                                "top",
                            )?)),
                    ),
                ),
                (
                    "gap",
                    Number(
                        (u.number(u.path(c, &["_setter_inverse_mouse", "y"])?))
                            - (u.number(u.get(
                                u.send(u.get(c, "_slider_mouse_sens")?, "getBounds", &[c])?,
                                "bottom",
                            )?)),
                    ),
                ),
            ]);
            u.set(this, "_controlsSpacing", space)?;
        }
        let box_ = u.path(this, &["_mouse", "check", "box"])?;
        let vertical = u.path(this, &["_mouse", "slider"])?;
        u.set(box_, "x", u.get(space, "boxX")?)?;
        u.set(
            box_,
            "y",
            u.plus(u.get(space, "slider")?, u.get(space, "box")?),
        )?;
        u.set(vertical, "x", u.path(c, &["_slider_mouse_sens", "x"])?)?;
        u.set(
            vertical,
            "y",
            u.add(&[
                u.get(box_, "y")?,
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        u.add(&[
                            u.path(box_, &["textField", "y"])?,
                            u.path(box_, &["textField", "textHeight"])?,
                            Number(4.0),
                        ]),
                        Number(26.0),
                    ],
                )?,
                u.get(space, "gap")?,
                u.get(space, "sliderTop")?,
            ]),
        )?;
        let mut last = vertical;
        {
            let iteration_values = u.get(this, "_aims")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                aim = u.at(iteration_values, key_of)?;
                if u.truth(u.get(aim, "visible")?) {
                    u.set(
                        u.get(aim, "slider")?,
                        "x",
                        u.path(c, &["_slider_mouse_sens", "x"])?,
                    )?;
                    u.set(
                        u.get(aim, "slider")?,
                        "y",
                        u.add(&[
                            u.get(u.send(last, "getBounds", &[c])?, "bottom")?,
                            u.get(space, "gap")?,
                            u.get(space, "sliderTop")?,
                        ]),
                    )?;
                    last = u.get(aim, "slider")?;
                }
            }
        }
        u.set(
            u.get(c, "_setter_inverse_mouse")?,
            "y",
            u.plus(u.get(last, "y")?, u.get(space, "box")?),
        )?;
        u.set(
            u.get(c, "s_lobby")?,
            "y",
            u.plus(
                u.path(c, &["_setter_inverse_mouse", "y"])?,
                u.get(space, "heading")?,
            ),
        )?;
        u.set(
            u.get(c, "keysLobby")?,
            "y",
            u.plus(u.path(c, &["s_lobby", "y"])?, u.get(space, "list")?),
        )?;
        let chat_rows = Number(f64::from(u.int(
            if (!u.path(c, &["keysChat", "dataProvider"])?.missing())
                && (u.compare(
                    u.path(c, &["keysChat", "dataProvider", "length"])?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            {
                u.path(c, &["keysChat", "dataProvider", "length"])?
            } else {
                Number(3.0)
            },
        )));
        u.set(u.get(c, "keysChat")?, "x", u.path(c, &["keysGame", "x"])?)?;
        u.set(
            u.get(c, "keysChat")?,
            "y",
            Number(
                (u.number(u.get(space, "bottom")?))
                    - ((u.number(chat_rows)) * (u.number(u.path(c, &["keysChat", "rowHeight"])?))),
            ),
        )?;
        u.set(
            u.get(c, "s_chat_keys")?,
            "x",
            u.plus(u.path(c, &["keysGame", "x"])?, u.get(space, "headingX")?),
        )?;
        u.set(
            u.get(c, "s_chat_keys")?,
            "y",
            Number(
                (u.number(u.path(c, &["keysChat", "y"])?)) - (u.number(u.get(space, "chatList")?)),
            ),
        )?;
        u.set(
            u.get(c, "keysGame")?,
            "height",
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "floor",
                    &[Number(
                        (((u.number(u.path(c, &["s_chat_keys", "y"])?))
                            - (u.number(
                                u.get(u.class("survarium.menu.Settings")?, "GAME_LIST_GAP")?,
                            )))
                            - (u.number(u.path(c, &["keysGame", "y"])?)))
                            / (u.number(u.path(c, &["keysGame", "rowHeight"])?)),
                    )],
                )?)) * (u.number(u.path(c, &["keysGame", "rowHeight"])?)),
            ),
        )?;
        {
            let iteration_values = u.list(&[
                u.text("keysGame"),
                u.text("keysChat"),
                u.text("s_chat_keys"),
                u.text("s_game"),
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                list = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if u.is(u.at(c, list)?, u.class("DisplayObject")?) {
                    u.set(
                        u.cast(u.at(c, list)?, u.class("DisplayObject")?),
                        "visible",
                        Flag(false),
                    )?;
                }
            }
        }
        u.set(
            u.get(c, "s_lobby")?,
            "x",
            u.plus(u.path(c, &["keysGame", "x"])?, u.get(space, "headingX")?),
        )?;
        u.set(u.get(c, "s_lobby")?, "y", u.path(c, &["keysGame", "y"])?)?;
        u.set(u.get(c, "keysLobby")?, "x", u.path(c, &["keysGame", "x"])?)?;
        u.set(
            u.get(c, "keysLobby")?,
            "y",
            u.plus(u.path(c, &["s_lobby", "y"])?, u.get(space, "list")?),
        )?;
        u.set(
            u.get(c, "keysLobby")?,
            "mouseEnabled",
            u.set(u.get(c, "keysLobby")?, "mouseChildren", Flag(false))?,
        )?;
        u.set(u.get(c, "keysLobby")?, "focusable", Flag(false))?;
        u.send(
            u.get(this, "_accel")?,
            "layout",
            &[
                u.get(c, "s_lobby")?,
                u.path(c, &["s_lobby", "x"])?,
                u.add(&[
                    u.path(c, &["keysLobby", "y"])?,
                    u.path(c, &["keysLobby", "height"])?,
                    u.get(u.class("survarium.menu.Settings")?, "GROUP_GAP")?,
                ]),
                u.get(space, "gap")?,
                u.get(space, "sliderTop")?,
            ],
        )?;
        let invert = u.get(c, "_setter_inverse_mouse")?;
        let buttons_top = Number(u.number(u.plus(
            u.get(invert, "y")?,
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.add(&[
                        u.path(invert, &["textField", "y"])?,
                        u.path(invert, &["textField", "textHeight"])?,
                        Number(4.0),
                    ]),
                    Number(26.0),
                ],
            )?,
        )));
        u.send(
            u.get(this, "_keysWindow")?,
            "layout",
            &[
                u.get(c, "button_default_controls")?,
                u.path(c, &["_slider_mouse_sens", "x"])?,
                u.get(u.class("survarium.menu.Settings")?, "LEFT_COLUMN_END")?,
                u.plus(
                    buttons_top,
                    u.get(u.class("survarium.menu.Settings")?, "BUTTONS_GAP")?,
                ),
            ],
        )?;
        Ok(Undefined)
    }

    fn check_options(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.path(this, &["_hudGroup", "options"])?,
            "concat",
            &[u.list(&[u.get(this, "_tankAutostart")?, u.get(this, "_perfReadout")?])],
        )
    }

    fn check_named(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let mut option: Value;
        {
            let iteration_values = u.send(this, "checkOptions", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                option = u.at(iteration_values, key_of)?;
                if u.equals(u.get(option, "name")?, name) {
                    return Ok(option);
                }
            }
        }
        Ok(Null)
    }

    fn place_perf_readout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let c = u.get(this, "settings_content")?;
        let last = u.cast(
            u.at(c, u.text("_distance_detail"))?,
            u.class("DisplayObject")?,
        );
        if (((last.missing()) || (!u.equals(u.get(c, "currentFrame")?, Number(3.0))))
            || (u.get(c, "_fullscreen")?.missing()))
            || (u.get(c, "_vsync")?.missing())
        {
            return Ok(Undefined);
        }
        u.set(
            u.path(this, &["_perfReadout", "box"])?,
            "x",
            u.get(last, "x")?,
        )?;
        let picker = u.path(this, &["_renderer", "occlusion", "picker"])?;
        u.set(picker, "x", u.get(last, "x")?)?;
        u.set(picker, "y", u.plus(u.get(last, "y")?, Number(27.0)))?;
        u.set(picker, "width", u.get(last, "width")?)?;
        u.set(picker, "height", u.get(last, "height")?)?;
        u.send(
            u.path(this, &["_renderer", "renderScale"])?,
            "layout",
            &[last, u.plus(u.get(picker, "y")?, Number(27.0))],
        )?;
        u.set(
            u.path(this, &["_perfReadout", "box"])?,
            "y",
            u.plus(
                u.path(this, &["_renderer", "renderScale", "menu", "y"])?,
                u.path(this, &["_renderer", "renderScale", "menu", "height"])?,
            ),
        )?;
        u.set(
            u.path(this, &["_renderer", "lowLatency", "box"])?,
            "x",
            u.get(last, "x")?,
        )?;
        u.set(
            u.path(this, &["_renderer", "lowLatency", "box"])?,
            "y",
            Number(
                (u.number(u.plus(
                    u.path(this, &["_perfReadout", "box", "y"])?,
                    u.path(c, &["_vsync", "y"])?,
                ))) - (u.number(u.path(c, &["_fullscreen", "y"])?)),
            ),
        )?;
        u.send(u.path(this, &["_renderer", "effects"])?, "layout", &[])?;
        Ok(Undefined)
    }

    fn check_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let mut option: Value;
        {
            let iteration_values = u.send(this, "checkOptions", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                option = u.at(iteration_values, key_of)?;
                if u.equals(u.get(option, "box")?, control) {
                    return Ok(option);
                }
            }
        }
        Ok(Null)
    }

    fn on_check_select(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            this,
            "checkChanged",
            &[u.send(this, "checkOf", &[u.get(event, "target")?])?],
        )?;
        Ok(Undefined)
    }

    fn check_changed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let option = Value::arg(args, 0);

        let box_ = u.get(option, "box")?;
        if u.truth(u.get(option, "pending")?) {
            if !u.equals(u.at(u.get(this, "_changed")?, box_)?, Number(1.0)) {
                u.put(u.get(this, "_changed")?, box_, Number(1.0))?;
                u.set(
                    this,
                    "_changes",
                    u.plus(u.get(this, "_changes")?, Number(1.0)),
                )?;
            }
        } else if u.equals(u.at(u.get(this, "_changed")?, box_)?, Number(1.0)) {
            u.put(u.get(this, "_changed")?, box_, Number(0.0))?;
            u.set(
                this,
                "_changes",
                Number((u.number(u.get(this, "_changes")?)) - (1.0)),
            )?;
        }
        u.send(this, "checkButtons", &[])?;
        Ok(Undefined)
    }

    fn check_buttons(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_changes")?)) {
            u.set(u.get(this, "btn_accept")?, "enabled", Flag(false))?;
            u.set(
                u.get(this, "btn_cancel")?,
                "label",
                u.get(this, "_exitLabel")?,
            )?;
        } else {
            u.set(u.get(this, "btn_accept")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "btn_cancel")?,
                "label",
                u.get(this, "_cancelLabel")?,
            )?;
        }
        Ok(Undefined)
    }

    fn update_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let element_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let is_baseline = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));

        let value: Value;
        let ignoring: Value;
        let control = u.at(
            u.get(this, "settings_content")?,
            u.at(u.at(u.get(this, "_element_map")?, tab_index)?, element_id)?,
        )?;
        if (u.truth(control))
            && (!u
                .at(
                    u.at(u.get(this, "_content_values")?, tab_index)?,
                    element_id,
                )?
                .missing())
        {
            value = u.at(
                u.at(u.get(this, "_content_values")?, tab_index)?,
                element_id,
            )?;
            if u.truth(is_baseline) {
                u.put(u.get(this, "_elements")?, control, value)?;
            }
            if ((u.is(control, u.class("survarium.menu.OptionSlider")?))
                || (u.is(control, u.class("scaleform.clik.controls.OptionStepper")?)))
                || (u.is(control, u.class("scaleform.clik.controls.DropdownMenu")?))
            {
                if (u.truth(is_baseline)) || (u.at(u.get(this, "_changed")?, control)?.missing()) {
                    u.put(u.get(this, "_changed")?, control, Number(0.0))?;
                }
                if (u.truth(is_baseline))
                    && (u.is(control, u.class("survarium.menu.OptionSlider")?))
                {
                    u.set(control, "defaultValue", value)?;
                }
                u.set(control, "selectedIndex", value)?;
                if (u.truth(is_baseline))
                    && (u.is(control, u.class("scaleform.clik.controls.OptionStepper")?))
                {
                    ignoring = Flag(u.truth(u.get(this, "_ignoreChange")?));
                    u.set(this, "_ignoreChange", Flag(true))?;
                    u.send(control, "validateNow", &[])?;
                    u.set(this, "_ignoreChange", ignoring)?;
                }
            } else if u.is(control, u.class("survarium.buttons.CheckBoxMultiline")?) {
                if (u.truth(is_baseline)) || (u.at(u.get(this, "_changed")?, control)?.missing()) {
                    u.put(u.get(this, "_changed")?, control, Number(0.0))?;
                }
                u.set(
                    control,
                    "selected",
                    u.send(this, "flip", &[control, value])?,
                )?;
            }
            if u.is(control, u.class("scaleform.clik.core.UIComponent")?) {
                u.send(control, "invalidateData", &[])?;
            }
        }
        u.send(u.get(this, "_mouse")?, "followMain", &[])?;
        Ok(Undefined)
    }

    fn update_values(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let is_baseline = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));

        if !(u.truth(u.at(u.get(this, "_content_values")?, tab_index)?)) {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.get(u.at(u.get(this, "_content_values")?, tab_index)?, "length")?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(this, "update_value", &[tab_index, i, is_baseline])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn contre_pass_hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "contre_pass", &[])?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn contre_pass(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut option: Value;
        let mut weapon_control: Value;
        u.set(this, "_changes", Number(0.0))?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_language", "menu"])?,
            Number(0.0),
        )?;
        u.send(u.get(this, "_language")?, "revert", &[])?;
        {
            let iteration_values = u.send(this, "checkOptions", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                option = u.at(iteration_values, key_of)?;
                u.put(u.get(this, "_changed")?, u.get(option, "box")?, Number(0.0))?;
                u.send(option, "revert", &[])?;
            }
        }
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_crosshair", "menu"])?,
            Number(0.0),
        )?;
        u.send(u.get(this, "_crosshair")?, "revert", &[])?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_hitMarkers", "menu"])?,
            Number(0.0),
        )?;
        u.send(u.get(this, "_hitMarkers")?, "revert", &[])?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_mouse", "check", "box"])?,
            Number(0.0),
        )?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_mouse", "slider"])?,
            Number(0.0),
        )?;
        u.send(u.get(this, "_mouse")?, "revert", &[])?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_fov", "slider"])?,
            Number(0.0),
        )?;
        u.send(u.get(this, "_fov")?, "revert", &[])?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_holdTime", "slider"])?,
            Number(0.0),
        )?;
        u.send(u.get(this, "_holdTime")?, "revert", &[])?;
        u.put(
            u.get(this, "_changed")?,
            u.get(this, "_keysWindow")?,
            Number(0.0),
        )?;
        {
            let iteration_values = u.path(this, &["_weaponView", "controls"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                weapon_control = u.at(iteration_values, key_of)?;
                u.put(u.get(this, "_changed")?, weapon_control, Number(0.0))?;
            }
        }
        u.send(u.get(this, "_weaponView")?, "revert", &[])?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_renderer", "menu"])?,
            Number(0.0),
        )?;
        u.send(u.get(this, "_renderer")?, "revert", &[])?;
        u.put(
            u.get(this, "_changed")?,
            u.path(this, &["_microphone", "menu"])?,
            Number(0.0),
        )?;
        u.send(u.get(this, "_microphone")?, "revert", &[])?;
        u.send(this, "checkButtons", &[])?;
        u.send(
            u.get(this, "settings_content")?,
            "gotoAndStop",
            &[u.plus(u.path(this, &["tabs", "selectedIndex"])?, Number(1.0))],
        )?;
        u.send(
            this,
            "create_labels",
            &[u.path(this, &["tabs", "selectedIndex"])?],
        )?;
        u.send(
            this,
            "create_content",
            &[u.at(
                u.get(this, "_content")?,
                u.path(this, &["tabs", "selectedIndex"])?,
            )?],
        )?;
        if u.equals(
            u.path(this, &["tabs", "selectedIndex"])?,
            u.get(u.class("survarium.menu.Settings")?, "KEYS_TAB")?,
        ) {
            u.send(this, "applyKeys", &[])?;
        }
        u.send(
            this,
            "update_values",
            &[u.path(this, &["tabs", "selectedIndex"])?, Flag(true)],
        )?;
        Ok(Undefined)
    }

    fn take_action(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let message_data: Value;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("options_tab_changed"),
                Number(f64::from(u.int(u.get(event, "index")?) as u32)),
            ],
        )?;
        if u.truth(u.path(this, &["btn_accept", "enabled"])?) {
            message_data = u.record(&[
                (
                    "text",
                    u.at(
                        u.get(u.class("survarium.menu.Settings")?, "_labels_dict")?,
                        u.text("apply_changes_msg"),
                    )?,
                ),
                ("selectedIndex", u.get(this, "_lastIndex")?),
                ("onNo", u.get(this, "contre_pass")?),
                ("onYes", u.get(this, "contre_pass")?),
                (
                    "label_ok",
                    u.at(
                        u.get(u.class("survarium.menu.Settings")?, "_labels_dict")?,
                        u.text("button_ok"),
                    )?,
                ),
                (
                    "label_cancel",
                    u.at(
                        u.get(u.class("survarium.menu.Settings")?, "_labels_dict")?,
                        u.text("button_cancel"),
                    )?,
                ),
            ]);
            u.send(
                u.class("survarium.controls.Message")?,
                "showMessage",
                &[u.text("applySettings"), message_data, Flag(true)],
            )?;
        } else {
            u.send(
                u.get(this, "settings_content")?,
                "gotoAndStop",
                &[u.plus(u.get(event, "index")?, Number(1.0))],
            )?;
        }
        u.send(
            this,
            "create_labels",
            &[if u.equals(u.get(event, "index")?, Number(-1.0)) {
                Number(0.0)
            } else {
                u.path(this, &["tabs", "selectedIndex"])?
            }],
        )?;
        u.send(
            this,
            "create_content",
            &[u.at(
                u.get(this, "_content")?,
                if u.equals(u.get(event, "index")?, Number(-1.0)) {
                    Number(0.0)
                } else {
                    u.path(this, &["tabs", "selectedIndex"])?
                },
            )?],
        )?;
        u.set(this, "_lastIndex", u.get(event, "index")?)?;
        if u.equals(
            u.get(event, "index")?,
            u.get(u.class("survarium.menu.Settings")?, "KEYS_TAB")?,
        ) {
            u.send(this, "applyKeys", &[])?;
        }
        u.set(this, "_ignoreChange", Flag(true))?;
        u.send(this, "update_values", &[u.get(event, "index")?, Flag(true)])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "endRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn end_render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_ignoreChange", Flag(false))?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "endRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_render_values(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "update_values",
            &[u.path(this, &["tabs", "selectedIndex"])?, Flag(true)],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onRenderValues")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "KEYS_TAB", Number(1.0))?;
        u.set(
            this,
            "HUD_OPTIONS",
            u.list(&[
                u.text("srp_hide_scores"),
                u.text("srp_map_names"),
                u.text("srp_minimap_names"),
            ]),
        )?;
        u.set(
            this,
            "MAP_OPTIONS",
            u.list(&[u.text("srp_map_names"), u.text("srp_minimap_names")]),
        )?;
        u.set(this, "RESTART_GAP", Number(8.0))?;
        u.set(
            this,
            "INVERTED",
            u.list(&[u.text("_setter_static_show_quests")]),
        )?;
        u.set(this, "VOICE_GAP", Number(12.0))?;
        u.set(this, "GAME_LIST_GAP", Number(4.0))?;
        u.set(this, "LEFT_COLUMN_END", Number(289.0))?;
        u.set(this, "BUTTONS_GAP", Number(18.0))?;
        u.set(this, "GROUP_GAP", Number(12.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_changed", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "_elements", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "_setters", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "_content", u.construct(u.class("Array")?, &[])?)?;
        u.set(
            this,
            "_content_values",
            u.list(&[u.list(&[]), u.list(&[]), u.list(&[]), u.list(&[])]),
        )?;
        u.set(this, "_labels_map", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_element_map", u.construct(u.class("Array")?, &[])?)?;
        u.set(
            this,
            "_tabs_map",
            u.list(&[
                u.text("gameplay_options_type"),
                u.text("controllers_options_type"),
                u.text("video_options_type"),
                u.text("sound_options_type"),
            ]),
        )?;
        u.set(this, "_exitLabel", u.text("_exitLabel"))?;
        u.set(this, "_cancelLabel", u.text("_cancelLabel"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}
