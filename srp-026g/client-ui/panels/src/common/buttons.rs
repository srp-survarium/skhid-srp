use super::*;

pub mod button_click {
    use super::*;
    pub const BUTTON_CLICK: Panel = Panel {
        name: "survarium.buttons.ButtonClick",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_mouseOver", Kind::Boolean),
            Method("updateText", update_text),
            Method("configUI", config_ui),
            Write("enabled", set_enabled),
            Method("handleMouseRelease", handle_mouse_release),
            Method("setState", set_state),
            Method("handleMouseRollOut", handle_mouse_roll_out),
            Method("handleMouseRollOver", handle_mouse_roll_over),
        ],
        start: None,
        create: Some(build),
    };

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "updateText", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "configUI", &[])?;
        if (!(u.truth(u.get(this, "constraintsDisabled")?))) && (u.truth(u.get(this, "textField")?))
        {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textField"),
                    u.get(this, "textField")?,
                    Number(f64::from(1_i32 | 2_i32)),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.Button", "enabled", value)?;
        u.set(this, "mouseEnabled", Flag(true))?;
        Ok(Undefined)
    }

    fn handle_mouse_release(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.base_send(
            this,
            "scaleform.clik.controls.Button",
            "handleMouseRelease",
            &[event],
        )?;
        if u.truth(u.get(this, "enabled")?) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("sound_play"), Number(0.0)],
            )?;
        }
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);

        let mut prefix: Value;
        let mut sl: Value;
        let mut j: Value;
        let mut this_label: Value;
        u.set(this, "_state", state)?;
        let prefixes = u.send(this, "getStatePrefixes", &[])?;
        let states = u.at(u.get(this, "_stateMap")?, state)?;
        if (states.missing()) || (u.equals(u.get(states, "length")?, Number(0.0))) {
            return Ok(Undefined);
        }
        let l = Number(f64::from(u.int(u.get(prefixes, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            prefix = u.coerce(u.at(prefixes, i)?, Kind::String);
            sl = Number(f64::from(u.int(u.get(states, "length")?) as u32));
            j = Number(0.0);

            while u.compare(j, sl, Comparison::Less) {
                u.iteration()?;
                this_label = u.coerce(u.plus(prefix, u.at(states, j)?), Kind::String);
                if u.truth(u.at(u.get(this, "_labelHash")?, this_label)?) {
                    u.set(this, "_newFrame", this_label)?;
                    u.send(this, "invalidateState", &[])?;
                    return Ok(Undefined);
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn handle_mouse_roll_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let sf_event = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let index = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "mouseIdx")?
        }) as u32));
        u.set(this, "_mouseOver", Flag(false))?;
        if u.truth(u.get(event, "buttonDown")?) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ButtonEvent")?,
                    &[u.text("dragOut")],
                )?],
            )?;
            if u.truth(Number(f64::from(
                u.int(u.get(this, "_mouseDown")?)
                    & u.int(Number(f64::from((1_i32).wrapping_shl(u.int(index) as u32)))),
            ))) && !u.get(this, "stage")?.missing()
            {
                u.send(
                    u.get(this, "stage")?,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                        u.get(this, "handleReleaseOutside")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            }
            if (u.truth(u.get(this, "lockDragStateChange")?))
                || (!(u.truth(u.get(this, "enabled")?)))
            {
                return Ok(Undefined);
            }
            u.send(this, "setState", &[u.text("out")])?;
        } else {
            if !(u.truth(u.get(this, "enabled")?)) {
                return Ok(Undefined);
            }
            u.send(this, "setState", &[u.text("out")])?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_roll_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.get(this, "enabled")?) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("sound_play"), Number(1.0)],
            )?;
        }
        let sf_event = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let mouse_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "mouseIdx")?
        }) as u32));
        u.set(this, "_mouseOver", Flag(true))?;
        if u.truth(u.get(event, "buttonDown")?) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ButtonEvent")?,
                    &[u.text("dragOver")],
                )?],
            )?;
            if !(u.truth(u.get(this, "enabled")?)) {
                return Ok(Undefined);
            }
            if (u.truth(u.get(this, "lockDragStateChange")?))
                && (u.truth(Number(f64::from(
                    u.int(Number(f64::from(
                        (u.int(u.get(this, "_mouseDown")?)).wrapping_shl(u.int(mouse_idx) as u32),
                    ))) & 1_i32,
                ))))
            {
                return Ok(Undefined);
            }
            if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
                u.send(
                    this,
                    "setState",
                    &[if u.get(this, "focusIndicator")?.missing() {
                        u.text("down")
                    } else {
                        u.text("kb_down")
                    }],
                )?;
            } else {
                u.send(this, "setState", &[u.text("over")])?;
            }
        } else {
            if !(u.truth(u.get(this, "enabled")?)) {
                return Ok(Undefined);
            }
            u.send(this, "setState", &[u.text("over")])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        u.set(
            this,
            "_stateMap",
            u.record(&[
                ("up", u.list(&[u.text("up")])),
                ("over", u.list(&[u.text("over")])),
                ("down", u.list(&[u.text("down")])),
                ("release", u.list(&[u.text("over")])),
                ("out", u.list(&[u.text("up")])),
                ("disabled", u.list(&[u.text("disabled")])),
                ("selecting", u.list(&[u.text("over")])),
                ("toggle", u.list(&[u.text("up")])),
                ("kb_selecting", u.list(&[u.text("up")])),
                ("kb_release", u.list(&[u.text("up")])),
                ("kb_down", u.list(&[u.text("down")])),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod button_over {
    use super::*;
    pub const BUTTON_OVER: Panel = Panel {
        name: "survarium.buttons.ButtonOver",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Write("enabled", set_enabled),
            Write("selected", set_selected),
            Method("changeFocus", change_focus),
            Method("setState", set_state),
            Method("handleReleaseOutside", handle_release_outside),
            Method("handleMouseRelease", handle_mouse_release),
            Method("handleMouseRollOut", handle_mouse_roll_out),
            Method("handleMouseRollOver", handle_mouse_roll_over),
        ],
        start: None,
        create: Some(build),
    };

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "enabled")?, value) {
            return Ok(Undefined);
        }
        u.base_set(this, "scaleform.clik.controls.Button", "enabled", value)?;
        u.set(this, "mouseChildren", Flag(false))?;
        let state: Value =
            if u.truth(u.base_get(this, "scaleform.clik.controls.Button", "enabled")?) {
                u.text("up")
            } else {
                u.text("disabled")
            };
        u.send(this, "setState", &[state])?;
        Ok(Undefined)
    }

    fn set_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "_selected")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_selected", value)?;
        u.send(this, "validateNow", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "SELECT")?])?],
        )?;
        Ok(Undefined)
    }

    fn change_focus(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state_name = u.coerce(Value::arg(args, 0), Kind::String);

        let mut prefix: Value;
        let mut state_count: Value;
        let mut j: Value;
        let mut frame_label: Value;
        u.set(this, "_state", state_name)?;
        let prefixes = u.send(this, "getStatePrefixes", &[])?;
        let states = u.at(u.get(this, "_stateMap")?, state_name)?;
        if (states.missing()) || (u.equals(u.get(states, "length")?, Number(0.0))) {
            return Ok(Undefined);
        }
        let prefix_count = Number(f64::from(u.int(u.get(prefixes, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, prefix_count, Comparison::Less) {
            u.iteration()?;
            prefix = u.coerce(u.at(prefixes, i)?, Kind::String);
            state_count = Number(f64::from(u.int(u.get(states, "length")?) as u32));
            j = Number(0.0);

            while u.compare(j, state_count, Comparison::Less) {
                u.iteration()?;
                frame_label = u.coerce(u.plus(prefix, u.at(states, j)?), Kind::String);
                if u.truth(u.at(u.get(this, "_labelHash")?, frame_label)?) {
                    u.set(this, "_newFrame", frame_label)?;
                    u.send(this, "invalidateState", &[])?;
                    return Ok(Undefined);
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn handle_release_outside(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        u.set(this, "_autoRepeatEvent", Null)?;
        if u.truth(u.send(
            this,
            "contains",
            &[u.cast(u.get(event, "target")?, u.class("DisplayObject")?)],
        )?) {
            return Ok(Undefined);
        }
        let sf_event = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let mouse_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "mouseIdx")?
        }) as u32));
        let btn_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "buttonIdx")?
        }) as u32));
        if !u.equals(btn_idx, Number(0.0)) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "handleReleaseOutside")?,
                Flag(false),
            ],
        )?;
        u.set(
            this,
            "_mouseDown",
            Number(f64::from(
                u.int(u.get(this, "_mouseDown")?)
                    ^ u.int(Number(f64::from(
                        (1_i32).wrapping_shl(u.int(mouse_idx) as u32),
                    ))),
            )),
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ButtonEvent")?,
                &[u.text("releaseOutside")],
            )?],
        )?;
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        u.send(this, "setState", &[u.text("release")])?;
        Ok(Undefined)
    }

    fn handle_mouse_release(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.base_send(
            this,
            "scaleform.clik.controls.Button",
            "handleMouseRelease",
            &[event],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(0.0)],
        )?;
        Ok(Undefined)
    }

    fn handle_mouse_roll_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let sf_event = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let index = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "mouseIdx")?
        }) as u32));
        if u.truth(u.get(event, "buttonDown")?) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ButtonEvent")?,
                    &[u.text("dragOut")],
                )?],
            )?;
            if u.truth(Number(f64::from(
                u.int(u.get(this, "_mouseDown")?)
                    & u.int(Number(f64::from((1_i32).wrapping_shl(u.int(index) as u32)))),
            ))) && !u.get(this, "stage")?.missing()
            {
                u.send(
                    u.get(this, "stage")?,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                        u.get(this, "handleReleaseOutside")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            }
            if (u.truth(u.get(this, "lockDragStateChange")?))
                || (!(u.truth(u.get(this, "enabled")?)))
            {
                return Ok(Undefined);
            }
            if (!(u.truth(u.get(this, "_isRepeating")?)))
                || (u.equals(u.get(this, "_state")?, u.text("over")))
            {
                u.send(this, "setState", &[u.text("out")])?;
            }
        } else {
            if !(u.truth(u.get(this, "enabled")?)) {
                return Ok(Undefined);
            }
            u.send(this, "setState", &[u.text("out")])?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_roll_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(1.0)],
        )?;
        let sf_event = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let mouse_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "mouseIdx")?
        }) as u32));
        if u.truth(u.get(event, "buttonDown")?) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ButtonEvent")?,
                    &[u.text("dragOver")],
                )?],
            )?;
            if !(u.truth(u.get(this, "enabled")?)) {
                return Ok(Undefined);
            }
            if (u.truth(u.get(this, "lockDragStateChange")?))
                && (u.truth(Number(f64::from(
                    u.int(Number(f64::from(
                        (u.int(u.get(this, "_mouseDown")?)).wrapping_shl(u.int(mouse_idx) as u32),
                    ))) & 1_i32,
                ))))
            {
                return Ok(Undefined);
            }
            u.send(this, "setState", &[u.text("over")])?;
        } else {
            if !(u.truth(u.get(this, "enabled")?)) {
                return Ok(Undefined);
            }
            u.send(this, "setState", &[u.text("over")])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        u.set(
            this,
            "_stateMap",
            u.record(&[
                ("up", u.list(&[u.text("up")])),
                ("over", u.list(&[u.text("over")])),
                ("down", u.list(&[u.text("down")])),
                ("release", u.list(&[u.text("up")])),
                ("out", u.list(&[u.text("up")])),
                ("disabled", u.list(&[u.text("disabled")])),
                ("selecting", u.list(&[u.text("over")])),
                ("toggle", u.list(&[u.text("up")])),
                ("kb_selecting", u.list(&[u.text("up")])),
                ("kb_release", u.list(&[u.text("up")])),
                ("kb_down", u.list(&[u.text("down")])),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod button_styled_label {
    use super::*;
    pub const BUTTON_STYLED_LABEL: Panel = Panel {
        name: "survarium.buttons.ButtonStyledLabel",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[
            Field("ENABLED_STATE", Kind::Uint),
            Field("INVALID_STATE", Kind::Uint),
            Field("DISABLED_STATE", Kind::Uint),
        ],
        instance: &[
            Field("invalidOverlay", Kind::Reference),
            Method("configUI", config_ui),
            Write("data", set_data),
            Method("updateText", update_text),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "configUI", &[])?;
        if u.truth(u.get(this, "invalidOverlay")?) {
            u.set(u.get(this, "invalidOverlay")?, "mouseEnabled", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.base_set(this, "survarium.buttons.ButtonClick", "data", value)?;
        u.set(this, "label", u.path(this, &["_data", "label"])?)?;
        if u.truth(u.get(this, "invalidOverlay")?) {
            u.set(
                u.get(this, "invalidOverlay")?,
                "visible",
                Flag(u.equals(
                    u.path(this, &["_data", "state"])?,
                    u.get(
                        u.class("survarium.buttons.ButtonStyledLabel")?,
                        "INVALID_STATE",
                    )?,
                )),
            )?;
        }
        if !u.path(this, &["_data", "enabled"])?.missing() {
            u.set(this, "enabled", u.path(this, &["_data", "enabled"])?)?;
        } else {
            u.set(
                this,
                "enabled",
                Flag(!u.equals(
                    u.path(this, &["_data", "state"])?,
                    u.get(
                        u.class("survarium.buttons.ButtonStyledLabel")?,
                        "DISABLED_STATE",
                    )?,
                )),
            )?;
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "textField")?) {
            u.set(
                u.get(this, "textField")?,
                "styleSheet",
                u.get(u.class("MainScene")?, "textStyleSheet")?,
            )?;
            u.set(u.get(this, "textField")?, "text", u.get(this, "_label")?)?;
            u.set(
                u.get(this, "textField")?,
                "alpha",
                if u.truth(u.get(this, "enabled")?) {
                    Number(1.0)
                } else {
                    Number(0.5)
                },
            )?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "INVALID_STATE", Number(1.0))?;
        u.set(this, "DISABLED_STATE", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod button_warning {
    use super::*;
    pub const BUTTON_WARNING: Panel = Panel {
        name: "survarium.buttons.ButtonWarning",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("background", Kind::Reference),
            Field("textFieldNotification", Kind::Reference),
            Field("borderOffset", Kind::Uint),
            Field("startSize", Kind::Uint),
            Method("showWarning", show_warning),
            Method("hideMe", hide_me),
        ],
        start: None,
        create: Some(build),
    };

    fn show_warning(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message = u.coerce(Value::arg(args, 0), Kind::String);
        let target_width: Value;
        if u.truth(message) {
            u.set(this, "alpha", Number(1.0))?;
            u.set(this, "visible", Flag(true))?;
            u.set(u.get(this, "textFieldNotification")?, "text", message)?;
            target_width = Number(u.number(u.plus(
                u.path(this, &["textFieldNotification", "textWidth"])?,
                Number((u.number(u.get(this, "borderOffset")?)) * (2.0)),
            )));
            u.set(u.get(this, "textFieldNotification")?, "width", Number(1.0))?;
            u.set(
                u.get(this, "background")?,
                "width",
                u.get(this, "startSize")?,
            )?;
            u.set(u.get(this, "textFieldNotification")?, "alpha", Number(1.0))?;
            u.set(u.get(this, "background")?, "alpha", Number(1.0))?;
            u.send(u.class("com.greensock.TweenLite")?, "killTweensOf", &[this])?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "killTweensOf",
                &[u.get(this, "textFieldNotification")?],
            )?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "killTweensOf",
                &[u.get(this, "background")?],
            )?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    u.get(this, "textFieldNotification")?,
                    Number(1.0),
                    u.record(&[("width", target_width)]),
                ],
            )?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    u.get(this, "background")?,
                    Number(1.0),
                    u.record(&[
                        (
                            "width",
                            u.plus(target_width, u.path(this, &["textFieldNotification", "x"])?),
                        ),
                        ("onComplete", u.get(this, "hideMe")?),
                    ]),
                ],
            )?;
        } else {
            u.set(this, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn hide_me(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                this,
                Number(0.7),
                u.record(&[("delay", Number(3.0)), ("alpha", Number(0.0))]),
            ],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "borderOffset", Number(6.0))?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(this, "startSize", u.path(this, &["background", "width"])?)?;
        Ok(Undefined)
    }
}

pub mod check_box_multiline {
    use super::*;
    pub const CHECK_BOX_MULTILINE: Panel = Panel {
        name: "survarium.buttons.CheckBoxMultiline",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("style", Kind::Reference),
            Method("updateText", update_text),
            Method("configUI", config_ui),
        ],
        start: None,
        create: Some(build),
    };

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "textField")?) {
            u.set(u.get(this, "textField")?, "multiline", Flag(true))?;
            u.set(
                u.get(this, "textField")?,
                "styleSheet",
                u.get(this, "style")?,
            )?;
            u.send(
                u.class("scaleform.gfx.TextFieldEx")?,
                "setVerticalAlign",
                &[u.get(this, "textField")?, u.text("center")],
            )?;
        }
        u.base_send(
            this,
            "survarium.controls.UnfocusedCheckBox",
            "updateText",
            &[],
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.controls.UnfocusedCheckBox",
            "configUI",
            &[],
        )?;
        u.set(this, "preventAutosizing", Flag(false))?;
        let mut style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#5b6261"))?;
        u.send(
            u.get(this, "style")?,
            "setStyle",
            &[u.text("gray"), style_object],
        )?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#BCCBCB"))?;
        u.send(
            u.get(this, "style")?,
            "setStyle",
            &[u.text("white"), style_object],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "style", u.construct(u.class("StyleSheet")?, &[])?)?;
        u.base_init(this, "survarium.controls.UnfocusedCheckBox", &[])?;
        Ok(Undefined)
    }
}
