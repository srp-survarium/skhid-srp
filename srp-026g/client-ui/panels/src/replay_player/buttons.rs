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

pub mod player_view_button {
    use super::*;
    pub const PLAYER_VIEW_BUTTON: Panel = Panel {
        name: "survarium.buttons.PlayerViewButton",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnFirstView", Kind::Reference),
            Field("btnThirdView", Kind::Reference),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "configUI", &[])?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "mouseChildren", Flag(true))?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "textField")?,
                "textColor",
                if u.equals(u.path(this, &["_data", "team"])?, Number(2.0)) {
                    u.get(u.class("survarium.constants.Colors")?, "ENEMY")?
                } else {
                    u.get(u.class("survarium.constants.Colors")?, "OTHER_PLAYER")?
                },
            )?;
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
        }
        Ok(Undefined)
    }
}
