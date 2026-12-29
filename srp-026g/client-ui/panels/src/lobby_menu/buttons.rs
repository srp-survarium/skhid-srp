use super::*;

pub mod bottom_tab {
    use super::*;
    pub const BOTTOM_TAB: Panel = Panel {
        name: "survarium.buttons.BottomTab",
        base: "survarium.buttons.ButtonBlink",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("icon", Kind::Reference),
            Field("new_icon", Kind::Reference),
            Field("background", Kind::Reference),
            Field("overlay", Kind::Reference),
            Field("flashInterval", Kind::Int),
            Field("_actualWidth", Kind::Int),
            Field("_maxSize", Kind::Uint),
            Write("width", set_width),
            Read("width", get_width),
            Write("data", set_data),
            Method("fnc_flash", fnc_flash),
            Method("configUI", config_ui),
            Method("updateText", update_text),
            Method("draw", draw),
            Method("close", close),
            Method("setState", set_state),
            Method("stepClose", step_close),
            Method("updateBackgroundWidth", update_background_width),
            Method("step", step),
        ],
        start: None,
        create: Some(build),
    };

    fn set_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.truth(u.get(this, "background")?) {
            u.send(this, "updateBackgroundWidth", &[value])?;
        } else {
            u.base_set(this, "survarium.buttons.ButtonBlink", "width", value)?;
        }
        Ok(Undefined)
    }

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "background")?) {
            return Ok(Number(u.number(u.path(this, &["background", "width"])?)));
        }
        Ok(Number(u.number(u.base_get(
            this,
            "survarium.buttons.ButtonBlink",
            "width",
        )?)))
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn fnc_flash(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?;
        u.base_send(this, "survarium.buttons.ButtonBlink", "configUI", &[])?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "background")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "overlay")?, "visible", Flag(false))?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
        }
        u.set(this, "width", u.get(this, "_actualWidth")?)?;
        if ((u.truth(u.get(this, "_data")?))
            && ((u.truth(u.get(this, "selected")?))
                || (!(u.truth(u.path(this, &["_data", "blink"])?)))))
            && (!u.equals(u.get(this, "flashInterval")?, Number(-1.0)))
        {
            u.builtin(Builtin::CancelInterval, &[u.get(this, "flashInterval")?])?;
            u.set(this, "flashInterval", Number(-1.0))?;
            u.set(u.get(this, "_data")?, "blink", Flag(false))?;
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
            u.set(this, "blink", Flag(false))?;
        }
        let _ = (u.truth(u.send(this, "isInvalid", &[u.text("size")])?))
            || (u.truth(u.send(this, "isInvalid", &[u.text("data")])?));

        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_data")?)
            && (u.truth(u.path(this, &["_data", "blink"])?))
            && (u.equals(u.get(this, "flashInterval")?, Number(-1.0)))
        {
            u.send(this, "invalidate", &[u.text("state")])?;
            u.set(
                this,
                "flashInterval",
                u.builtin(
                    Builtin::Interval,
                    &[u.get(this, "fnc_flash")?, Number(200.0)],
                )?,
            )?;
            u.set(this, "blink", Flag(true))?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            if u.truth(u.get(this, "_newFrame")?) {
                u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
                u.set(this, "_newFrame", Null)?;
            }
            if u.truth(u.get(this, "_newFocusIndicatorFrame")?) {
                u.send(
                    u.get(this, "focusIndicator")?,
                    "gotoAndPlay",
                    &[u.get(this, "_newFocusIndicatorFrame")?],
                )?;
                u.set(this, "_newFocusIndicatorFrame", Null)?;
            }
            u.send(this, "updateAfterStateChange", &[])?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ComponentEvent")?,
                    &[u.text("stateChange")],
                )?],
            )?;
            u.send(this, "invalidate", &[u.text("size")])?;
        }
        if (u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
            || (u.truth(u.send(this, "isInvalid", &[u.text("state")])?))
        {
            u.send(this, "updateText", &[])?;
            if !u.equals(
                u.get(this, "autoSize")?,
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            ) {
                u.send(this, "invalidateSize", &[])?;
            }
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            if !(u.truth(u.get(this, "preventAutosizing")?)) {
                u.send(this, "alignForAutoSize", &[])?;
                u.send(
                    this,
                    "setActualSize",
                    &[u.get(this, "_width")?, u.get(this, "_height")?],
                )?;
            }
            if !(u.truth(u.get(this, "constraintsDisabled")?)) {
                u.send(
                    u.get(this, "constraints")?,
                    "update",
                    &[u.get(this, "width")?, u.get(this, "_height")?],
                )?;
            }
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?)
            && (u.truth(u.get(this, "parent")?))
            && (u.is(
                u.path(this, &["parent", "parent"])?,
                u.class("scaleform.clik.controls.ButtonBar")?,
            ))
        {
            u.send(
                u.cast(
                    u.path(this, &["parent", "parent"])?,
                    u.class("scaleform.clik.controls.ButtonBar")?,
                ),
                "invalidateSize",
                &[],
            )?;
        }
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("chat_tab_close"), u.path(this, &["_data", "id"])?],
        )?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);

        let mut prefix: Value;
        let mut sl: Value;
        let mut j: Value;
        let mut this_label: Value;
        if (u.truth(u.get(this, "_data")?)) && (u.is(u.get(this, "_data")?, u.class("Object")?)) {
            u.set(this, "_state", state)?;
        }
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

    fn step_close(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let new_size = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number((u.number(u.get(this, "width")?)) - (20.0)),
                Number(80.0),
            ],
        )?)));
        u.set(this, "_actualWidth", new_size)?;
        if u.truth(u.get(this, "background")?) {
            u.send(this, "updateBackgroundWidth", &[new_size])?;
        }
        u.send(this, "invalidateSize", &[])?;
        if u.compare(u.get(this, "width")?, Number(80.0), Comparison::LessEqual) {
            u.send(
                this,
                "removeEventListener",
                &[u.get(e, "type")?, u.get(this, "stepClose")?],
            )?;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("chat_tab_close"), u.path(this, &["_data", "id"])?],
            )?;
            return Ok(Undefined);
        }
        Ok(Undefined)
    }

    fn update_background_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(
            u.get(this, "overlay")?,
            "width",
            Number((u.number(value)) - (6.0)),
        )?;
        u.set(u.get(this, "background")?, "width", value)?;
        Ok(Undefined)
    }

    fn step(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let new_size = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                u.plus(u.get(this, "width")?, Number(25.0)),
                u.get(this, "_maxSize")?,
            ],
        )?)));
        u.set(this, "_actualWidth", new_size)?;
        if u.truth(u.get(this, "background")?) {
            u.send(this, "updateBackgroundWidth", &[new_size])?;
        }
        u.send(this, "invalidateSize", &[])?;
        if u.compare(
            u.get(this, "width")?,
            u.get(this, "_maxSize")?,
            Comparison::GreaterEqual,
        ) {
            u.send(
                this,
                "removeEventListener",
                &[u.get(e, "type")?, u.get(this, "step")?],
            )?;
            return Ok(Undefined);
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "flashInterval", Number(-1.0))?;
        u.set(this, "_actualWidth", Number(82.0))?;
        u.set(this, "_maxSize", Number(146.0))?;
        u.base_init(this, "survarium.buttons.ButtonBlink", &[])?;
        u.send(
            this,
            "addEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "step")?],
        )?;
        Ok(Undefined)
    }
}

pub mod button_arrow {
    use super::*;
    pub const BUTTON_ARROW: Panel = Panel {
        name: "survarium.buttons.ButtonArrow",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("arrowIcon", Kind::Reference),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "configUI", &[])?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "updateText", &[])?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
            u.set(
                u.get(this, "arrowIcon")?,
                "visible",
                Flag(!u.path(this, &["_data", "options"])?.missing()),
            )?;
        }
        Ok(Undefined)
    }
}

pub mod button_blink {
    use super::*;
    pub const BUTTON_BLINK: Panel = Panel {
        name: "survarium.buttons.ButtonBlink",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[Write("blink", set_blink)],
        start: None,
        create: Some(build),
    };

    fn set_blink(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.send(
            this,
            "setState",
            &[if u.truth(value) {
                u.text("blink")
            } else {
                u.text("up")
            }],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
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
                ("blink", u.list(&[u.text("blink")])),
                ("blink_down", u.list(&[u.text("blink_down")])),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod button_clan_rank {
    use super::*;
    pub const BUTTON_CLAN_RANK: Panel = Panel {
        name: "survarium.buttons.ButtonClanRank",
        base: "survarium.buttons.ButtonDataLabel",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnChangeName", Kind::Reference),
            Method("configUI", config_ui),
            Method("onChangeName", on_change_name),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonDataLabel", "configUI", &[])?;
        u.set(this, "mouseChildren", Flag(true))?;
        u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?;
        u.send(
            u.get(this, "btnChangeName")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onChangeName")?],
        )?;
        Ok(Undefined)
    }

    fn on_change_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("rename")])?],
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonDataLabel", "updateText", &[])?;
        u.set(u.get(this, "btnChangeName")?, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod button_click_play {
    use super::*;
    pub const BUTTON_CLICK_PLAY: Panel = Panel {
        name: "survarium.buttons.ButtonClickPlay",
        base: "scaleform.clik.controls.Button",
        interfaces: &["survarium.interfaces.ISubSystem"],
        shared: &[],
        instance: &[
            Field("_mouseOver", Kind::Boolean),
            Field("textField2", Kind::Reference),
            Field("_subsystemName", Kind::String),
            Read("subsystem_name", get_subsystem_name),
            Write("subsystem_name", set_subsystem_name),
            Write("enabled", set_enabled),
            Write("visible", set_visible),
            Read("subsystem_enable", get_subsystem_enable),
            Write("subsystem_enable", set_subsystem_enable),
            Read("subsystem_active", get_subsystem_active),
            Write("subsystem_active", set_subsystem_active),
            Method("configUI", config_ui),
            Method("updateText", update_text),
            Method("handleMouseRelease", handle_mouse_release),
            Method("setState", set_state),
            Method("handleMouseRollOut", handle_mouse_roll_out),
            Method("handleMouseRollOver", handle_mouse_roll_over),
        ],
        start: None,
        create: Some(build),
    };

    fn get_subsystem_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_subsystemName")?, Kind::String))
    }

    fn set_subsystem_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_subsystemName", value)?;
        Ok(Undefined)
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(value) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("subsystemEnabled")])?],
            )?;
        } else {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("subsystemDisabled")])?],
            )?;
        }
        u.base_set(this, "scaleform.clik.controls.Button", "enabled", value)?;
        Ok(Undefined)
    }

    fn set_visible(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if !(u.truth(value)) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("subsystemDeactivated")])?],
            )?;
        }
        u.base_set(this, "scaleform.clik.controls.Button", "visible", value)?;
        Ok(Undefined)
    }

    fn get_subsystem_enable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "enabled")?)))
    }

    fn set_subsystem_enable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "enabled", value)?;
        Ok(Undefined)
    }

    fn get_subsystem_active(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.get(this, "visible")?;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "parent")?
            }
        })))
    }

    fn set_subsystem_active(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("subsystemActivated")])?],
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "configUI", &[])?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "constraintsDisabled", Flag(true))?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        // Both layers have an authored caption while the lobby waits for
        // localization. An explicit empty string can still clear it.
        let label = u.get(this, "_label")?;
        if !label.missing() {
            for layer in ["textField", "textField2"] {
                u.set(u.get(this, layer)?, "text", label)?;
            }
        }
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
            &[u.text("sound_play"), Number(3.0)],
        )?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);

        let mut prefix: Value;
        let mut state_count: Value;
        let mut j: Value;
        let mut frame_label: Value;
        if (u.truth(u.get(this, "_data")?)) && (u.is(u.get(this, "_data")?, u.class("Object")?)) {
            u.set(this, "_state", state)?;
        }
        if u.equals(state, u.text("down")) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("sound_play"), Number(2.0)],
            )?;
        }
        let prefixes = u.send(this, "getStatePrefixes", &[])?;
        let states = u.at(u.get(this, "_stateMap")?, state)?;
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

    fn handle_mouse_roll_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let event_ex = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let mouse_index = Number(f64::from(u.int(if event_ex.missing() {
            Number(0.0)
        } else {
            u.get(event_ex, "mouseIdx")?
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
                    & u.int(Number(f64::from(
                        (1_i32).wrapping_shl(u.int(mouse_index) as u32),
                    ))),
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

        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(1.0)],
        )?;
        let event_ex = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let mouse_index = Number(f64::from(u.int(if event_ex.missing() {
            Number(0.0)
        } else {
            u.get(event_ex, "mouseIdx")?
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
                        (u.int(u.get(this, "_mouseDown")?)).wrapping_shl(u.int(mouse_index) as u32),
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

pub mod button_data_label {
    use super::*;
    pub const BUTTON_DATA_LABEL: Panel = Panel {
        name: "survarium.buttons.ButtonDataLabel",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[Method("updateText", update_text)],
        start: None,
        create: None,
    };

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "textField")?)) && (u.truth(u.get(this, "_data")?)) {
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
        }
        Ok(Undefined)
    }
}

pub mod button_friends {
    use super::*;
    pub const BUTTON_FRIENDS: Panel = Panel {
        name: "survarium.buttons.ButtonFriends",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("invitesIcon", Kind::Reference),
            Field("background", Kind::Reference),
            Field("icon", Kind::Reference),
            Field("_invites", Kind::Uint),
            Write("invites", set_invites),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn set_invites(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_invites", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "configUI", &[])?;
        u.set(this, "constraintsDisabled", Flag(true))?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let total_w: Value;
        u.base_send(this, "survarium.buttons.ButtonClick", "updateText", &[])?;
        if !u.equals(u.get(this, "_invites")?, Number(0.0)) {
            u.set(u.get(this, "invitesIcon")?, "visible", Flag(true))?;
            total_w = Number(f64::from(u.int(u.add(&[
                u.path(this, &["icon", "width"])?,
                Number(3.0),
                u.path(this, &["textField", "textWidth"])?,
                Number(5.0),
                u.path(this, &["invitesIcon", "width"])?,
            ]))));
            u.set(
                u.get(this, "icon")?,
                "x",
                Number(((134.0) - (u.number(total_w))) / (2.0)),
            )?;
            u.set(
                u.get(this, "textField")?,
                "x",
                u.add(&[
                    u.path(this, &["icon", "x"])?,
                    u.path(this, &["icon", "width"])?,
                    Number(3.0),
                ]),
            )?;
            u.set(
                u.get(this, "invitesIcon")?,
                "x",
                u.add(&[
                    u.path(this, &["textField", "x"])?,
                    u.path(this, &["textField", "textWidth"])?,
                    Number(5.0),
                ]),
            )?;
            if !u.equals(
                u.path(this, &["invitesIcon", "textField", "text"])?,
                u.send(u.get(this, "_invites")?, "toString", &[])?,
            ) {
                u.set(
                    u.path(this, &["invitesIcon", "textField"])?,
                    "text",
                    u.send(u.get(this, "_invites")?, "toString", &[])?,
                )?;
            }
        } else {
            u.set(u.get(this, "invitesIcon")?, "visible", Flag(false))?;
            total_w = Number(f64::from(u.int(u.add(&[
                u.path(this, &["icon", "width"])?,
                Number(3.0),
                u.path(this, &["textField", "textWidth"])?,
            ]))));
            u.set(
                u.get(this, "icon")?,
                "x",
                Number(((134.0) - (u.number(total_w))) / (2.0)),
            )?;
            u.set(
                u.get(this, "textField")?,
                "x",
                u.add(&[
                    u.path(this, &["icon", "x"])?,
                    u.path(this, &["icon", "width"])?,
                    Number(3.0),
                ]),
            )?;
            u.set(
                u.get(this, "invitesIcon")?,
                "x",
                u.path(this, &["icon", "x"])?,
            )?;
        }
        u.set(
            u.get(this, "icon")?,
            "y",
            u.plus(u.path(this, &["textField", "y"])?, Number(5.0)),
        )?;
        u.set(
            u.get(this, "invitesIcon")?,
            "y",
            Number((u.number(u.path(this, &["icon", "y"])?)) - (6.0)),
        )?;
        Ok(Undefined)
    }
}

pub mod button_icon_center {
    use super::*;
    pub const BUTTON_ICON_CENTER: Panel = Panel {
        name: "survarium.buttons.ButtonIconCenter",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("icon", Kind::Reference),
            Method("configUI", config_ui),
            Write("data", set_data),
            Method("updateAfterStateChange", update_after_state_change),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "configUI", &[])?;
        if (!(u.truth(u.get(this, "constraintsDisabled")?)))
            && (u.truth(u.get(this, "constraints")?))
        {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[u.text("icon"), u.get(this, "icon")?, Number(16.0)],
            )?;
        }
        u.set(
            this,
            "tooltipRendererName",
            u.text("SrvProfileTipRendererStyled"),
        )?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if (u.truth(value)) && (!u.get(value, "enabled")?.missing()) {
            u.set(this, "enabled", u.get(value, "enabled")?)?;
        }
        u.base_set(this, "survarium.buttons.ButtonClick", "data", value)?;
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        if ((!u.get(this, "constraints")?.missing())
            && (!(u.truth(u.get(this, "constraintsDisabled")?))))
            && (!u.get(this, "icon")?.missing())
        {
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("icon"), u.get(this, "icon")?],
            )?;
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "updateText", &[])?;
        if u.truth(u.get(this, "icon")?) {
            u.send(
                u.get(this, "icon")?,
                "gotoAndStop",
                &[if u.truth(u.get(this, "_data")?) {
                    u.path(this, &["_data", "icon"])?
                } else {
                    Number(1.0)
                }],
            )?;
        }
        Ok(Undefined)
    }
}

pub mod button_notification {
    use super::*;
    pub const BUTTON_NOTIFICATION: Panel = Panel {
        name: "survarium.buttons.ButtonNotification",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("icon", Kind::Reference),
            Field("background", Kind::Reference),
            Field("emptyBack", Kind::Reference),
            Field("textFieldNotification", Kind::Reference),
            Field("iconType", Kind::Reference),
            Field("borderOffset", Kind::Uint),
            Method("updateText", update_text),
            Method("configUI", config_ui),
            Read("data", get_data),
            Write("data", set_data),
        ],
        start: None,
        create: Some(build),
    };

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "updateText",
            &[],
        )?;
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
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_get(this, "scaleform.clik.controls.ListItemRenderer", "data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let text_width: Value;
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "data",
            value,
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.set(this, "visible", Flag(true))?;
            u.set(
                u.get(this, "textFieldNotification")?,
                "text",
                u.path(this, &["_data", "label"])?,
            )?;
            text_width = Number(u.number(u.plus(
                u.path(this, &["textFieldNotification", "textWidth"])?,
                Number(4.0),
            )));
            u.set(
                u.get(this, "emptyBack")?,
                "width",
                u.plus(text_width, u.get(this, "borderOffset")?),
            )?;
            if !(u.truth(u.path(this, &["_data", "created"])?)) {
                u.send(
                    u.get(this, "iconType")?,
                    "gotoAndStop",
                    &[
                        if u.equals(u.path(this, &["_data", "type"])?, Number(1.0)) {
                            Number(1.0)
                        } else {
                            Number(2.0)
                        },
                    ],
                )?;
                u.send(u.get(this, "icon")?, "gotoAndPlay", &[Number(2.0)])?;
                u.set(u.get(this, "textFieldNotification")?, "width", Number(1.0))?;
                u.set(u.get(this, "_data")?, "created", Flag(true))?;
                u.set(u.get(this, "background")?, "width", Number(4.0))?;
                u.send(
                    u.class("com.greensock.TweenLite")?,
                    "to",
                    &[
                        u.get(this, "textFieldNotification")?,
                        Number(0.2),
                        u.record(&[("delay", Number(0.2)), ("width", text_width)]),
                    ],
                )?;
                u.send(
                    u.class("com.greensock.TweenLite")?,
                    "to",
                    &[
                        u.get(this, "background")?,
                        Number(0.2),
                        u.record(&[
                            ("delay", Number(0.2)),
                            ("width", u.plus(text_width, u.get(this, "borderOffset")?)),
                        ]),
                    ],
                )?;
            } else {
                u.send(u.get(this, "iconType")?, "gotoAndStop", &[Number(1.0)])?;
                u.send(u.get(this, "icon")?, "gotoAndStop", &[Number(1.0)])?;
                u.set(u.get(this, "textFieldNotification")?, "width", text_width)?;
                u.set(
                    u.get(this, "background")?,
                    "width",
                    u.plus(text_width, u.get(this, "borderOffset")?),
                )?;
            }
        } else {
            u.set(this, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "borderOffset", Number(6.0))?;
        u.base_init(this, "scaleform.clik.controls.ListItemRenderer", &[])?;
        Ok(Undefined)
    }
}

pub mod button_notification_faction_rank {
    use super::*;
    pub const BUTTON_NOTIFICATION_FACTION_RANK: Panel = Panel {
        name: "survarium.buttons.ButtonNotificationFactionRank",
        base: "survarium.buttons.ButtonNotificationLog",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("icon", Kind::Reference),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.buttons.ButtonNotificationLog",
            "configUI",
            &[],
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.buttons.ButtonNotificationLog",
            "updateText",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.send(
                u.get(this, "icon")?,
                "gotoAndStop",
                &[u.path(this, &["_data", "faction_id"])?],
            )?;
            u.set(u.get(this, "background")?, "height", Number(70.0))?;
        }
        Ok(Undefined)
    }
}

pub mod button_notification_invited {
    use super::*;
    pub const BUTTON_NOTIFICATION_INVITED: Panel = Panel {
        name: "survarium.buttons.ButtonNotificationInvited",
        base: "survarium.buttons.ButtonNotificationLog",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("labelCost", Kind::Reference),
            Field("textFieldReward", Kind::Reference),
            Method("configUI", config_ui),
            Method("onClicked", on_clicked),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.buttons.ButtonNotificationLog",
            "configUI",
            &[],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onClicked")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_clicked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(u.get(event, "target")?, this) {
            if u.equals(u.get(this, "_ignoreClick")?, Flag(true)) {
                u.set(this, "_ignoreClick", Flag(false))?;
            } else {
                u.send(
                    this,
                    "dispatchEvent",
                    &[u.construct(u.class("Event")?, &[u.text("showMessage")])?],
                )?;
            }
        } else {
            u.set(this, "_ignoreClick", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.buttons.ButtonNotificationLog",
            "updateText",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "labelCost")?,
                "mouseEnabled",
                u.set(u.get(this, "textFieldReward")?, "mouseEnabled", Flag(false))?,
            )?;
            u.set(
                u.get(this, "textFieldReward")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("reward")],
                )?,
            )?;
            u.set(
                u.get(this, "labelCost")?,
                "x",
                u.add(&[
                    u.path(this, &["textFieldReward", "x"])?,
                    u.path(this, &["textFieldReward", "textWidth"])?,
                    Number(9.0),
                ]),
            )?;
            u.set(
                u.get(this, "labelCost")?,
                "cost",
                u.path(this, &["_data", "reward"])?,
            )?;
            u.set(u.get(this, "background")?, "height", Number(79.0))?;
        }
        Ok(Undefined)
    }
}

pub mod button_notification_level_log {
    use super::*;
    pub const BUTTON_NOTIFICATION_LEVEL_LOG: Panel = Panel {
        name: "survarium.buttons.ButtonNotificationLevelLog",
        base: "survarium.buttons.ButtonNotificationLog",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("rewardField", Kind::Reference),
            Field("rewardBar", Kind::Reference),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let rewards: Value;
        u.base_send(
            this,
            "survarium.buttons.ButtonNotificationLog",
            "updateText",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "rewardField")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("reward")],
                )?,
            )?;
            u.set(u.get(this, "rewardBar")?, "spacing", Number(5.0))?;
            rewards = u.cast(u.path(this, &["_data", "reward"])?, u.class("Array")?);
            if u.truth(rewards) {
                u.set(
                    u.get(this, "rewardField")?,
                    "y",
                    u.add(&[
                        u.path(this, &["textField", "y"])?,
                        u.path(this, &["textField", "textHeight"])?,
                        Number(5.0),
                    ]),
                )?;
                u.set(
                    u.get(this, "rewardBar")?,
                    "y",
                    u.plus(u.path(this, &["rewardField", "y"])?, Number(1.0)),
                )?;
                u.set(
                    u.get(this, "rewardBar")?,
                    "dataProvider",
                    u.construct(u.class("scaleform.clik.data.DataProvider")?, &[rewards])?,
                )?;
                u.send(u.get(this, "rewardBar")?, "validateNow", &[])?;
            } else {
                u.set(u.get(this, "rewardBar")?, "visible", Flag(false))?;
                u.set(u.get(this, "rewardField")?, "visible", Flag(false))?;
                u.set(
                    u.get(this, "rewardBar")?,
                    "y",
                    u.set(u.get(this, "rewardField")?, "y", Number(0.0))?,
                )?;
            }
            u.set(u.get(this, "background")?, "height", Number(70.0))?;
        }
        Ok(Undefined)
    }
}

pub mod button_notification_log {
    use super::*;
    pub const BUTTON_NOTIFICATION_LOG: Panel = Panel {
        name: "survarium.buttons.ButtonNotificationLog",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("hideTimer", Kind::Int),
            Field("btnClose", Kind::Reference),
            Field("background", Kind::Reference),
            Field("closable", Kind::Boolean),
            Field("tween", Kind::Reference),
            Field("_hideTimer", Kind::Reference),
            Field("_hideTimeout", Kind::Int),
            Field("_ignoreClick", Kind::Boolean),
            Read("height", get_height),
            Write("height", set_height),
            Method("clearTimer", clear_timer),
            Method("clear", clear),
            Method("updateText", update_text),
            Method("configUI", config_ui),
            Method("onLogClicked", on_log_clicked),
            Method("onCloseEvent", on_close_event),
            Method("startTimer", start_timer),
            Method("stopTimer", stop_timer),
            Read("data", get_data),
            Write("data", set_data),
        ],
        start: None,
        create: Some(build),
    };

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(if u.truth(u.get(this, "background")?) {
            u.path(this, &["background", "height"])?
        } else {
            u.base_get(this, "scaleform.clik.controls.ListItemRenderer", "height")?
        })))
    }

    fn set_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "height",
            value,
        )?;
        Ok(Undefined)
    }

    fn clear_timer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.send(u.get(this, "_hideTimer")?, "stop", &[])?;
        u.send(
            u.get(this, "_hideTimer")?,
            "removeEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                u.get(this, "onCloseEvent")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "parent")?) {
            u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        }
        u.send(
            u.get(this, "btnClose")?,
            "removeEventListener",
            &[u.text("buttonClick"), u.get(this, "onCloseEvent")?],
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "updateText",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            if !u.path(this, &["_data", "hideTimer"])?.missing() {
                u.set(this, "hideTimer", u.path(this, &["_data", "hideTimer"])?)?;
            }
            u.set(
                u.get(this, "textField")?,
                "styleSheet",
                u.get(u.class("MainScene")?, "textStyleSheet")?,
            )?;
            u.set(
                u.get(this, "textField")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
            )?;
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "label"])?,
            )?;
            u.set(
                u.get(this, "background")?,
                "height",
                u.plus(u.path(this, &["textField", "textHeight"])?, Number(13.0)),
            )?;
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
        u.set(
            u.get(this, "btnClose")?,
            "visible",
            u.get(this, "closable")?,
        )?;
        if u.truth(u.path(this, &["btnClose", "visible"])?) {
            u.send(
                u.get(this, "btnClose")?,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "onCloseEvent")?],
            )?;
        }
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "mouseChildren", Flag(true))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onLogClicked")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_log_clicked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (u.truth(u.get(this, "_data")?))
            && (u.equals(u.path(this, &["_data", "type"])?, Number(2.0)))
        {
            if u.equals(u.get(event, "target")?, this) {
                if u.equals(u.get(this, "_ignoreClick")?, Flag(true)) {
                    u.set(this, "_ignoreClick", Flag(false))?;
                } else {
                    u.send(
                        this,
                        "dispatchEvent",
                        &[u.construct(u.class("Event")?, &[u.text("showMessage")])?],
                    )?;
                }
            } else {
                u.set(this, "_ignoreClick", Flag(true))?;
            }
        }
        Ok(Undefined)
    }

    fn on_close_event(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CLOSE")?])?],
        )?;
        Ok(Undefined)
    }

    fn start_timer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "_hideTimer")?, "start", &[])?;
        Ok(Undefined)
    }

    fn stop_timer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "_hideTimer")?, "stop", &[])?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_get(this, "scaleform.clik.controls.ListItemRenderer", "data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "data",
            value,
        )?;
        if u.truth(u.get(this, "_data")?) {
            if !(u.truth(u.send(
                u.get(this, "_hideTimer")?,
                "hasEventListener",
                &[u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?],
            )?)) {
                u.send(
                    u.get(this, "_hideTimer")?,
                    "addEventListener",
                    &[
                        u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                        u.get(this, "onCloseEvent")?,
                    ],
                )?;
                u.set(
                    u.get(this, "_hideTimer")?,
                    "delay",
                    u.path(this, &["_data", "hideTimer"])?,
                )?;
            }
            u.set(this, "visible", Flag(true))?;
        } else {
            u.set(this, "visible", Flag(false))?;
        }
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "hideTimer", Number(1.0))?;
        u.set(
            this,
            "_hideTimer",
            u.construct(u.class("Timer")?, &[Number(1000.0), Number(1.0)])?,
        )?;
        u.set(this, "_hideTimeout", Number(-1.0))?;
        u.base_init(this, "scaleform.clik.controls.ListItemRenderer", &[])?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                this,
                Number(0.2),
                u.record(&[
                    ("alpha", Number(1.0)),
                    ("delay", Number(0.5)),
                    (
                        "ease",
                        u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
                    ),
                ]),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod button_notification_match_log {
    use super::*;
    pub const BUTTON_NOTIFICATION_MATCH_LOG: Panel = Panel {
        name: "survarium.buttons.ButtonNotificationMatchLog",
        base: "survarium.buttons.ButtonNotificationLog",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("line", Kind::Reference),
            Field("rewardBar", Kind::Reference),
            Field("textFieldTime", Kind::Reference),
            Field("textFieldResult", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Method("configUI", config_ui),
            Method("onClicked", on_clicked),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.buttons.ButtonNotificationLog",
            "configUI",
            &[],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onClicked")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_clicked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(u.get(event, "target")?, this) {
            if u.equals(u.get(this, "_ignoreClick")?, Flag(true)) {
                u.set(this, "_ignoreClick", Flag(false))?;
            } else {
                u.send(
                    this,
                    "dispatchEvent",
                    &[u.construct(u.class("Event")?, &[u.text("showMessage")])?],
                )?;
            }
        } else {
            u.set(this, "_ignoreClick", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let rewards: Value;
        u.base_send(
            this,
            "survarium.buttons.ButtonNotificationLog",
            "updateText",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "rewardBar")?,
                "mouseEnabled",
                u.set(u.get(this, "line")?, "mouseEnabled", Flag(false))?,
            )?;
            u.set(u.get(this, "rewardBar")?, "mouseChildren", Flag(false))?;
            u.set(u.get(this, "rewardBar")?, "spacing", Number(5.0))?;
            u.set(
                u.get(this, "textField")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[
                        if u.compare(
                            u.path(this, &["_data", "match_result"])?,
                            Number(2.0),
                            Comparison::Greater,
                        ) {
                            u.text("victory")
                        } else {
                            u.text("defeat")
                        },
                    ],
                )?,
            )?;
            u.set(
                u.get(this, "textField")?,
                "textColor",
                if u.compare(
                    u.path(this, &["_data", "match_result"])?,
                    Number(2.0),
                    Comparison::Greater,
                ) {
                    Number(11790999.0)
                } else {
                    Number(13582914.0)
                },
            )?;
            u.set(
                u.get(this, "textFieldLabel")?,
                "text",
                u.add(&[
                    u.text("\""),
                    u.path(this, &["_data", "map_name"])?,
                    u.text("\""),
                ]),
            )?;
            u.set(
                u.get(this, "textFieldTime")?,
                "text",
                u.path(this, &["_data", "time"])?,
            )?;
            u.set(
                u.get(this, "textFieldResult")?,
                "text",
                u.path(this, &["_data", "result"])?,
            )?;
            rewards = u.cast(u.path(this, &["_data", "reward"])?, u.class("Array")?);
            if u.truth(rewards) {
                u.set(u.get(this, "rewardBar")?, "visible", Flag(true))?;
                u.send(u.get(this, "rewardBar")?, "setMaxFit", &[Flag(true)])?;
                u.set(
                    u.get(this, "rewardBar")?,
                    "dataProvider",
                    u.construct(u.class("scaleform.clik.data.DataProvider")?, &[rewards])?,
                )?;
                u.send(u.get(this, "rewardBar")?, "validateNow", &[])?;
            } else {
                u.set(u.get(this, "rewardBar")?, "visible", Flag(false))?;
            }
            u.set(u.get(this, "background")?, "height", Number(79.0))?;
        }
        Ok(Undefined)
    }
}

pub mod button_notification_quest_log {
    use super::*;
    pub const BUTTON_NOTIFICATION_QUEST_LOG: Panel = Panel {
        name: "survarium.buttons.ButtonNotificationQuestLog",
        base: "survarium.buttons.ButtonNotificationLog",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("questIcon", Kind::Reference),
            Field("line", Kind::Reference),
            Field("rewardField", Kind::Reference),
            Field("rewardBar", Kind::Reference),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let rewards: Value;
        let mut i: Value;
        u.base_send(
            this,
            "survarium.buttons.ButtonNotificationLog",
            "updateText",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.send(
                u.get(this, "questIcon")?,
                "gotoAndStop",
                &[u.path(this, &["_data", "icon"])?],
            )?;
            u.set(
                u.get(this, "rewardField")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("reward")],
                )?,
            )?;
            u.set(u.get(this, "rewardBar")?, "spacing", Number(5.0))?;
            rewards = u.cast(u.path(this, &["_data", "reward"])?, u.class("Array")?);
            if u.truth(rewards) {
                i = Number(0.0);

                while u.compare(i, u.get(rewards, "length")?, Comparison::Less) {
                    u.iteration()?;
                    u.set(
                        u.at(rewards, i)?,
                        "useMultiplier",
                        if !u.path(this, &["_data", "useMultiplier"])?.missing() {
                            u.path(this, &["_data", "useMultiplier"])?
                        } else {
                            Flag(true)
                        },
                    )?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
                u.set(
                    u.get(this, "rewardField")?,
                    "y",
                    u.add(&[
                        u.path(this, &["textField", "y"])?,
                        u.path(this, &["textField", "textHeight"])?,
                        Number(5.0),
                    ]),
                )?;
                u.set(
                    u.get(this, "rewardBar")?,
                    "y",
                    u.plus(u.path(this, &["rewardField", "y"])?, Number(1.0)),
                )?;
                u.set(
                    u.get(this, "rewardBar")?,
                    "dataProvider",
                    u.construct(u.class("scaleform.clik.data.DataProvider")?, &[rewards])?,
                )?;
                u.send(u.get(this, "rewardBar")?, "validateNow", &[])?;
                u.set(
                    u.get(this, "background")?,
                    "height",
                    u.plus(u.path(this, &["rewardBar", "y"])?, Number(40.0)),
                )?;
            } else {
                u.set(u.get(this, "rewardBar")?, "visible", Flag(false))?;
                u.set(u.get(this, "rewardField")?, "visible", Flag(false))?;
                u.set(
                    u.get(this, "rewardBar")?,
                    "y",
                    u.set(u.get(this, "rewardField")?, "y", Number(0.0))?,
                )?;
            }
            u.set(
                u.get(this, "line")?,
                "height",
                Number(
                    (u.number(u.path(this, &["background", "height"])?))
                        - ((2.0) * (u.number(u.path(this, &["line", "y"])?))),
                ),
            )?;
            u.set(
                u.get(this, "questIcon")?,
                "y",
                Number(
                    ((u.number(u.path(this, &["background", "height"])?))
                        - (u.number(u.path(this, &["questIcon", "height"])?)))
                        / (2.0),
                ),
            )?;
        }
        Ok(Undefined)
    }
}

pub mod button_progress {
    use super::*;
    pub const BUTTON_PROGRESS: Panel = Panel {
        name: "survarium.buttons.ButtonProgress",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldValue", Kind::Reference),
            Field("progress_track", Kind::Reference),
            Field("_progressMax", Kind::Int),
            Field("_progressValue", Kind::Number),
            Field("_progressLabel", Kind::String),
            Write("progress", set_progress),
            Write("progressLabel", set_progress_label),
            Read("progressLabel", get_progress_label),
            Method("updateText", update_text),
            Method("configUI", config_ui),
            Method("draw", draw),
        ],
        start: None,
        create: Some(build),
    };

    fn set_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if !u.equals(u.get(this, "_progressValue")?, value) {
            u.set(this, "_progressValue", value)?;
            u.send(this, "invalidateData", &[])?;
        }
        Ok(Undefined)
    }

    fn set_progress_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if !u.equals(u.get(this, "_progressLabel")?, value) {
            u.set(this, "_progressLabel", value)?;
            u.send(this, "invalidateData", &[])?;
        }
        Ok(Undefined)
    }

    fn get_progress_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_progressLabel")?, Kind::String))
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "updateText", &[])?;
        if u.truth(u.get(this, "textFieldValue")?) {
            u.set(
                u.get(this, "textFieldValue")?,
                "defaultTextFormat",
                u.send(u.get(this, "textFieldValue")?, "getTextFormat", &[])?,
            )?;
            u.set(
                u.get(this, "textFieldValue")?,
                "text",
                u.send(u.get(this, "_progressLabel")?, "toString", &[])?,
            )?;
        }
        if u.truth(u.get(this, "progress_track")?) {
            u.send(
                u.get(this, "progress_track")?,
                "gotoAndStop",
                &[Number(
                    ((1.0) - (u.number(u.get(this, "_progressValue")?))) * (100.0),
                )],
            )?;
        }
        u.set(
            this,
            "alpha",
            if u.truth(u.get(this, "enabled")?) {
                Number(1.0)
            } else {
                Number(0.4)
            },
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "configUI", &[])?;
        if !(u.truth(u.get(this, "constraints")?)) {
            u.set(
                this,
                "constraints",
                u.construct(
                    u.class("scaleform.clik.utils.Constraints")?,
                    &[this, u.text("counterScale")],
                )?,
            )?;
        }
        u.set(this, "constraintsDisabled", Flag(true))?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?)
            && u.truth(u.get(this, "constraints")?)
        {
            u.send(
                u.get(this, "constraints")?,
                "update",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_progressValue", Number(0.0))?;
        u.set(this, "_progressLabel", u.text(""))?;
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        if u.truth(u.get(this, "progress_track")?) {
            u.set(
                this,
                "_progressMax",
                u.path(this, &["progress_track", "width"])?,
            )?;
        }
        Ok(Undefined)
    }
}

pub mod button_quest_faction {
    use super::*;
    pub const BUTTON_QUEST_FACTION: Panel = Panel {
        name: "survarium.buttons.ButtonQuestFaction",
        base: "survarium.buttons.ButtonIconCenter",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("progressIndicator", Kind::Reference),
            Field("selectedIcon", Kind::Reference),
            Field("_active", Kind::Boolean),
            Field("statesActive", Kind::Reference),
            Method("configUI", config_ui),
            Write("data", set_data),
            Method("handleMouseRelease", handle_mouse_release),
            Method("updateAfterStateChange", update_after_state_change),
            Method("getStatePrefixes", get_state_prefixes),
            Method("updateText", update_text),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonIconCenter", "configUI", &[])?;
        if (!(u.truth(u.get(this, "constraintsDisabled")?)))
            && (u.truth(u.get(this, "constraints")?))
        {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("selectedIcon"),
                    u.get(this, "selectedIcon")?,
                    Number(2.0),
                ],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("progressIndicator"),
                    u.get(this, "progressIndicator")?,
                    Number(f64::from(1_i32 | 2_i32)),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if (u.truth(value)) && (!u.get(value, "faction_enabled")?.missing()) {
            u.set(this, "enabled", u.get(value, "faction_enabled")?)?;
        }
        u.set(this, "_active", {
            let test = value;
            if !u.truth(test) {
                test
            } else {
                u.get(value, "selected")?
            }
        })?;
        u.base_set(this, "survarium.buttons.ButtonIconCenter", "data", value)?;
        u.send(this, "invalidateData", &[])?;
        u.send(this, "setState", &[u.get(this, "state")?])?;
        u.send(this, "invalidateState", &[])?;
        Ok(Undefined)
    }

    fn handle_mouse_release(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let click_event: Value;
        u.set(this, "_autoRepeatEvent", Null)?;
        let event_ex = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
        let mouse_index = Number(f64::from(u.int(if event_ex.missing() {
            Number(0.0)
        } else {
            u.get(event_ex, "mouseIdx")?
        }) as u32));
        let button_index = Number(f64::from(u.int(if event_ex.missing() {
            Number(0.0)
        } else {
            u.get(event_ex, "buttonIdx")?
        }) as u32));
        if !u.equals(button_index, Number(0.0)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_mouseDown",
            Number(f64::from(
                u.int(u.get(this, "_mouseDown")?)
                    ^ u.int(Number(f64::from(
                        (1_i32).wrapping_shl(u.int(mouse_index) as u32),
                    ))),
            )),
        )?;
        if (u.equals(u.get(this, "_mouseDown")?, Number(0.0)))
            && (u.truth(u.get(this, "_repeatTimer")?))
        {
            u.send(u.get(this, "_repeatTimer")?, "stop", &[])?;
            u.send(u.get(this, "_repeatTimer")?, "reset", &[])?;
            u.send(
                u.get(this, "_repeatTimer")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "beginRepeat")?,
                ],
            )?;
            u.send(
                u.get(this, "_repeatTimer")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER")?,
                    u.get(this, "handleRepeat")?,
                ],
            )?;
            u.set(this, "_repeatTimer", Null)?;
        }
        u.send(this, "setState", &[u.text("release")])?;
        u.send(this, "handleClick", &[mouse_index])?;
        if !(u.truth(u.get(this, "_isRepeating")?)) {
            click_event = u.construct(
                u.class("scaleform.clik.events.ButtonEvent")?,
                &[
                    u.text("buttonClick"),
                    Flag(true),
                    Flag(false),
                    mouse_index,
                    button_index,
                    Flag(false),
                    Flag(false),
                ],
            )?;
            u.send(this, "dispatchEvent", &[click_event])?;
        }
        u.set(this, "_isRepeating", Flag(false))?;
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        if (!u.get(this, "constraints")?.missing())
            && (!(u.truth(u.get(this, "constraintsDisabled")?)))
        {
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[
                    u.text("progressIndicator"),
                    u.get(this, "progressIndicator")?,
                ],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("selectedIcon"), u.get(this, "selectedIcon")?],
            )?;
        }
        u.base_send(
            this,
            "survarium.buttons.ButtonIconCenter",
            "updateAfterStateChange",
            &[],
        )?;
        Ok(Undefined)
    }

    fn get_state_prefixes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.buttons.ButtonIconCenter",
            "getStatePrefixes",
            &[],
        )
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "selectedIcon")?,
            "visible",
            u.get(this, "_active")?,
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "_data")?,
                "icon",
                u.path(this, &["_data", "faction_id"])?,
            )?;
            u.set(
                u.get(this, "_data")?,
                "name",
                u.add(&[
                    u.send(
                        u.class("survarium.Util")?,
                        "styledChar",
                        &[u.path(this, &["_data", "faction_name"])?, u.text("white")],
                    )?,
                    u.text("\x0a"),
                    u.path(this, &["_data", "faction_label"])?,
                    u.send(
                        u.class("survarium.Util")?,
                        "styledChar",
                        &[u.text("fff\x0a\x0a\x0a"), u.text("small")],
                    )?,
                    u.path(this, &["_data", "faction_hint"])?,
                ]),
            )?;
            if u.truth(u.get(this, "progressIndicator")?) {
                u.set(u.get(this, "progressIndicator")?, "maximum", Number(100.0))?;
                u.set(
                    u.get(this, "progressIndicator")?,
                    "value",
                    u.path(this, &["_data", "faction_progress"])?,
                )?;
                u.send(u.get(this, "progressIndicator")?, "validateNow", &[])?;
            }
        }
        u.base_send(
            this,
            "survarium.buttons.ButtonIconCenter",
            "updateText",
            &[],
        )?;
        if (u.truth(u.get(this, "icon")?)) && (u.truth(u.get(this, "_data")?)) {
            if ((u.truth(u.get(this, "selected")?)) || (u.truth(u.get(this, "_active")?)))
                || (u.equals(u.get(this, "state")?, u.text("over")))
            {
                u.set(
                    u.get(this, "icon")?,
                    "alpha",
                    if u.truth(u.get(this, "enabled")?) {
                        Number(1.0)
                    } else {
                        Number(0.6)
                    },
                )?;
                u.set(
                    u.get(this, "progressIndicator")?,
                    "alpha",
                    u.path(this, &["icon", "alpha"])?,
                )?;
                u.set(
                    u.get(this, "selectedIcon")?,
                    "alpha",
                    if u.truth(u.get(this, "selected")?) {
                        Number(1.0)
                    } else {
                        Number(0.8)
                    },
                )?;
            } else {
                u.set(
                    u.get(this, "icon")?,
                    "alpha",
                    if u.equals(u.get(this, "enabled")?, Flag(true)) {
                        Number(0.8)
                    } else {
                        Number(0.3)
                    },
                )?;
                u.set(
                    u.get(this, "progressIndicator")?,
                    "alpha",
                    u.path(this, &["icon", "alpha"])?,
                )?;
                u.set(
                    u.get(this, "selectedIcon")?,
                    "alpha",
                    u.path(this, &["icon", "alpha"])?,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "statesActive",
            u.list(&[u.text("active_"), u.text("")]),
        )?;
        u.base_init(this, "survarium.buttons.ButtonIconCenter", &[])?;
        Ok(Undefined)
    }
}

pub mod button_reward_autosize {
    use super::*;
    pub const BUTTON_REWARD_AUTOSIZE: Panel = Panel {
        name: "survarium.buttons.ButtonRewardAutosize",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("icon", Kind::Reference),
            Method("configUI", config_ui),
            Read("width", get_width),
            Write("data", set_data),
            Method("updateContent", update_content),
            Method("draw", draw),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "configUI", &[])?;
        u.set(
            u.get(this, "textField")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(this, "preventAutosizing", Flag(true))?;
        if u.truth(u.get(this, "constraints")?) {
            u.send(u.get(this, "constraints")?, "removeAllElements", &[])?;
        }
        Ok(Undefined)
    }

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(if !u.get(this, "textField")?.missing() {
            u.plus(
                u.path(this, &["textField", "x"])?,
                u.path(this, &["textField", "textWidth"])?,
            )
        } else {
            u.base_get(this, "scaleform.clik.controls.Button", "width")?
        })))
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.send(this, "updateContent", &[])?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn update_content(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let use_multiplier: Value;
        if u.equals(u.path(this, &["_data", "type"])?, Number(2.0)) {
            u.send(u.get(this, "icon")?, "gotoAndStop", &[Number(1.0)])?;
            u.set(u.get(this, "icon")?, "visible", Flag(true))?;
        } else if u.equals(u.path(this, &["_data", "type"])?, Number(0.0)) {
            u.send(u.get(this, "icon")?, "gotoAndStop", &[Number(4.0)])?;
            u.set(u.get(this, "icon")?, "visible", Flag(true))?;
        } else if u.equals(u.path(this, &["_data", "type"])?, Number(1.0)) {
            u.send(
                u.get(this, "icon")?,
                "gotoAndStop",
                &[u.plus(Number(5.0), u.path(this, &["_data", "param"])?)],
            )?;
            u.set(u.get(this, "icon")?, "visible", Flag(true))?;
        } else if u.equals(u.path(this, &["_data", "type"])?, Number(3.0)) {
            u.set(u.get(this, "icon")?, "visible", Flag(false))?;
        } else if u.equals(u.path(this, &["_data", "type"])?, Number(5.0)) {
            u.send(u.get(this, "icon")?, "gotoAndStop", &[Number(11.0)])?;
            u.set(u.get(this, "icon")?, "visible", Flag(true))?;
        } else {
            u.set(u.get(this, "icon")?, "visible", Flag(false))?;
        }
        if u.equals(u.path(this, &["_data", "type"])?, Number(3.0)) {
            if !u.equals(u.path(this, &["_data", "amount"])?, Number(1.0)) {
                u.set(
                    u.get(this, "textField")?,
                    "text",
                    u.add(&[
                        u.string(u.path(this, &["_data", "item_name"])?),
                        u.text(" x"),
                        u.string(u.path(this, &["_data", "amount"])?),
                    ]),
                )?;
            } else {
                u.set(
                    u.get(this, "textField")?,
                    "text",
                    u.string(u.path(this, &["_data", "item_name"])?),
                )?;
            }
        } else {
            use_multiplier = Flag(u.truth(u.path(this, &["_data", "useMultiplier"])?));
            u.set(
                u.get(this, "textField")?,
                "text",
                u.send(
                    u.class("survarium.Util")?,
                    "getMoneyString",
                    &[Number(f64::from(u.int(Number(
                        (u.number(u.path(this, &["_data", "amount"])?))
                            * (u.number(if u.truth(use_multiplier) {
                                if u.equals(u.path(this, &["_data", "type"])?, Number(1.0)) {
                                    u.get(
                                        u.class("survarium.controls.PlayerInfo")?,
                                        "questRewardsMultiplierReputation",
                                    )?
                                } else {
                                    u.get(
                                        u.class("survarium.controls.PlayerInfo")?,
                                        "questRewardsMultiplierMoney",
                                    )?
                                }
                            } else {
                                Number(1.0)
                            })),
                    ))))],
                )?,
            )?;
        }
        u.set(
            u.get(this, "textField")?,
            "x",
            u.add(&[
                Number(
                    (u.number(u.get(u.send(u.get(this, "icon")?, "getRect", &[this])?, "x")?))
                        * (2.0),
                ),
                u.path(this, &["icon", "width"])?,
                Number(3.0),
            ]),
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "draw", &[])?;
        if (u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
            && (u.truth(u.get(this, "_data")?))
        {
            u.send(this, "updateContent", &[])?;
        }
        Ok(Undefined)
    }
}

pub mod button_short {
    use super::*;
    pub const BUTTON_SHORT: Panel = Panel {
        name: "survarium.buttons.ButtonShort",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[Method("updateText", update_text)],
        start: None,
        create: None,
    };

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "textField")?) {
            u.send(
                u.class("scaleform.gfx.TextFieldEx")?,
                "setVerticalAlign",
                &[u.get(this, "textField")?, u.text("center")],
            )?;
            u.set(u.get(this, "textField")?, "multiline", Flag(true))?;
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
            )?;
        }
        u.base_send(this, "survarium.buttons.ButtonClick", "updateText", &[])?;
        Ok(Undefined)
    }
}

pub mod button_styled_label_profile {
    use super::*;
    pub const BUTTON_STYLED_LABEL_PROFILE: Panel = Panel {
        name: "survarium.buttons.ButtonStyledLabelProfile",
        base: "survarium.buttons.ButtonStyledLabel",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("iconDisabled", Kind::Reference),
            Field("textFieldLevel", Kind::Reference),
            Field("btnChangeName", Kind::Reference),
            Method("configUI", config_ui),
            Method("onRenameClick", on_rename_click),
            Method("updateAfterStateChange", update_after_state_change),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonStyledLabel", "configUI", &[])?;
        if (!(u.truth(u.get(this, "constraintsDisabled")?)))
            && (u.truth(u.get(this, "constraints")?))
        {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("iconDisabled"),
                    u.get(this, "iconDisabled")?,
                    Number(32.0),
                ],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textFieldLevel"),
                    u.get(this, "textFieldLevel")?,
                    Number(1.0),
                ],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("btnChangeName"),
                    u.get(this, "btnChangeName")?,
                    Number(2.0),
                ],
            )?;
        }
        u.set(
            u.get(this, "textFieldLevel")?,
            "styleSheet",
            u.get(u.class("MainScene")?, "textStyleSheet")?,
        )?;
        u.send(
            u.get(this, "btnChangeName")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onRenameClick")?],
        )?;
        u.set(
            this,
            "tooltipRendererName",
            u.text("SrvTextHintRendererTip"),
        )?;
        u.set(this, "tipEnabled", Flag(true))?;
        Ok(Undefined)
    }

    fn on_rename_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("rename"), Flag(true)])?],
        )?;
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.buttons.ButtonStyledLabel",
            "updateAfterStateChange",
            &[],
        )?;
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        if ((!u.get(this, "constraints")?.missing())
            && (!(u.truth(u.get(this, "constraintsDisabled")?))))
            && (!u.get(this, "iconDisabled")?.missing())
        {
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("iconDisabled"), u.get(this, "iconDisabled")?],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("textFieldLevel"), u.get(this, "textFieldLevel")?],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("btnChangeName"), u.get(this, "btnChangeName")?],
            )?;
        }
        u.set(this, "mouseChildren", Flag(true))?;
        u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "iconDisabled")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "iconDisabled")?, "mouseChildren", Flag(false))?;
        u.set(u.get(this, "textFieldLevel")?, "mouseEnabled", Flag(false))?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let offset: Value;
        u.base_send(
            this,
            "survarium.buttons.ButtonStyledLabel",
            "updateText",
            &[],
        )?;

        u.set(
            u.get(this, "btnChangeName")?,
            "alpha",
            if u.equals(u.get(this, "state")?, u.text("over")) {
                Number(1.0)
            } else {
                Number(0.5)
            },
        )?;
        u.set(u.get(this, "btnChangeName")?, "visible", {
            let test = {
                let test = {
                    let test = u.get(this, "enabled")?;
                    if !u.truth(test) {
                        test
                    } else {
                        u.get(this, "_data")?
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.path(this, &["_data", "enabled"])?.missing())
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["_data", "editable"])?
            }
        })?;
        if (u.truth(u.get(this, "_data")?)) && (u.truth(u.get(this, "textFieldLevel")?)) {
            u.set(
                u.get(this, "textFieldLevel")?,
                "text",
                u.path(this, &["_data", "levelLabel"])?,
            )?;
        }
        if u.truth(u.get(this, "iconDisabled")?) {
            u.set(
                u.get(this, "iconDisabled")?,
                "visible",
                Flag(!(u.truth(u.get(this, "enabled")?))),
            )?;
            if u.truth(u.path(this, &["iconDisabled", "visible"])?) {
                offset = Number(f64::from(u.int(Number(
                    (((u.number(u.path(this, &["textField", "width"])?))
                        * (u.number(u.get(this, "scaleX")?)))
                        - (u.number(u.path(this, &["textField", "textWidth"])?)))
                        / (2.0),
                ))));
                u.set(
                    u.get(this, "iconDisabled")?,
                    "x",
                    Number(
                        ((1.0) / (u.number(u.get(this, "scaleX")?)))
                            * ((u.number(offset))
                                - (u.number(u.path(this, &["iconDisabled", "width"])?))),
                    ),
                )?;
            }
        }
        Ok(Undefined)
    }
}

pub mod button_tipped {
    use super::*;
    pub const BUTTON_TIPPED: Panel = Panel {
        name: "survarium.buttons.ButtonTipped",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.set(this, "_tooltipRenderer", u.class("SrvProfileTipRenderer")?)?;
        Ok(Undefined)
    }
}

pub mod check_box_icon {
    use super::*;
    pub const CHECK_BOX_ICON: Panel = Panel {
        name: "survarium.buttons.CheckBoxIcon",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("icon", Kind::Reference),
            Field("lockIcon", Kind::Reference),
            Field("_iconIndex", Kind::Uint),
            Write("iconIndex", set_icon_index),
            Method("updateText", update_text),
            Method("configUI", config_ui),
        ],
        start: None,
        create: None,
    };

    fn set_icon_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_iconIndex", value)?;
        u.send(
            u.get(this, "icon")?,
            "gotoAndStop",
            &[u.plus(u.get(this, "_iconIndex")?, Number(1.0))],
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.controls.UnfocusedCheckBox",
            "updateText",
            &[],
        )?;
        if (u.truth(u.get(this, "textField")?)) && (u.truth(u.get(this, "icon")?)) {
            u.set(
                u.get(this, "textField")?,
                "x",
                u.add(&[
                    u.path(this, &["icon", "x"])?,
                    u.path(this, &["icon", "width"])?,
                    Number(5.0),
                ]),
            )?;
        }
        if u.truth(u.get(this, "lockIcon")?) {
            u.set(this, "mouseChildren", Flag(true))?;
            u.set(this, "mouseEnabled", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.controls.UnfocusedCheckBox",
            "configUI",
            &[],
        )?;
        if u.truth(u.get(this, "constraints")?) {
            u.send(u.get(this, "constraints")?, "removeAllElements", &[])?;
        }
        u.set(this, "constraintsDisabled", Flag(true))?;
        u.set(this, "preventAutosizing", Flag(true))?;
        if u.truth(u.get(this, "lockIcon")?) {
            u.set(
                u.get(this, "lockIcon")?,
                "tooltipRendererName",
                u.text("SrvProfileTipRenderer"),
            )?;
            u.set(u.get(this, "icon")?, "mouseEnabled", Flag(false))?;
        }
        Ok(Undefined)
    }
}

pub mod check_box_value {
    use super::*;
    pub const CHECK_BOX_VALUE: Panel = Panel {
        name: "survarium.buttons.CheckBoxValue",
        base: "survarium.controls.UnfocusedCheckBox",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldValue", Kind::Reference),
            Field("icon", Kind::Reference),
            Field("_value", Kind::Number),
            Field("_money_type", Kind::Number),
            Write("value", set_value),
            Read("value", get_value),
            Write("money_type", set_money_type),
            Read("toggle", get_toggle),
            Write("toggle", set_toggle),
            Method("updateText", update_text),
            Read("money_type", get_money_type),
            Method("configUI", config_ui),
            Method("draw", draw),
        ],
        start: None,
        create: None,
    };

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "_value")?, new_value) {
            return Ok(Undefined);
        }
        u.set(this, "_value", new_value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_value")?)))
    }

    fn set_money_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_money_type", value)?;
        u.send(
            u.get(this, "icon")?,
            "gotoAndStop",
            &[u.plus(value, Number(1.0))],
        )?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_toggle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_toggle")?)))
    }

    fn set_toggle(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_toggle", value)?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_data")?) {
            u.set(this, "_value", u.path(this, &["_data", "value"])?)?;
            u.set(this, "money_type", u.path(this, &["_data", "money_type"])?)?;
        }
        u.base_send(
            this,
            "survarium.controls.UnfocusedCheckBox",
            "updateText",
            &[],
        )?;
        if u.truth(u.get(this, "textFieldValue")?) {
            u.set(
                u.get(this, "textFieldValue")?,
                "text",
                u.send(u.get(this, "_value")?, "toString", &[])?,
            )?;
        }
        if (u.truth(u.get(this, "textFieldValue")?)) && (u.truth(u.get(this, "icon")?)) {
            u.set(
                u.get(this, "textFieldValue")?,
                "x",
                u.add(&[
                    u.path(this, &["icon", "x"])?,
                    u.path(this, &["icon", "width"])?,
                    Number(5.0),
                ]),
            )?;
        }
        Ok(Undefined)
    }

    fn get_money_type(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_money_type")?)))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.controls.UnfocusedCheckBox",
            "configUI",
            &[],
        )?;
        if u.truth(u.get(this, "constraints")?) {
            u.send(u.get(this, "constraints")?, "removeAllElements", &[])?;
        }
        u.set(this, "constraintsDisabled", Flag(true))?;
        u.set(this, "preventAutosizing", Flag(true))?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
            && (u.truth(u.get(this, "_data")?))
        {
            u.set(this, "enabled", u.path(this, &["_data", "enabled"])?)?;
        }
        u.base_send(this, "survarium.controls.UnfocusedCheckBox", "draw", &[])?;
        Ok(Undefined)
    }
}

pub mod clan_invite_renderer {
    use super::*;
    pub const CLAN_INVITE_RENDERER: Panel = Panel {
        name: "survarium.buttons.ClanInviteRenderer",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[Field("statusMap", Kind::Reference)],
        instance: &[
            Field("btnCancel", Kind::Reference),
            Field("textFieldStatus", Kind::Reference),
            Method("updateText", update_text),
            Method("configUI", config_ui),
            Method("onCancelClicked", on_cancel_clicked),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "updateText",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.set(this, "visible", Flag(true))?;
            u.set(this, "mouseChildren", Flag(true))?;
            u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?;
            u.set(u.get(this, "textFieldStatus")?, "mouseEnabled", Flag(false))?;
            u.set(
                u.get(this, "btnCancel")?,
                "visible",
                u.path(this, &["_data", "cancelable"])?,
            )?;
            u.set(
                u.get(this, "btnCancel")?,
                "enabled",
                u.path(this, &["btnCancel", "visible"])?,
            )?;
            u.set(
                u.get(this, "textField")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
            u.set(
                u.get(this, "textFieldStatus")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.get(
                        u.at(
                            u.get(
                                u.class("survarium.buttons.ClanInviteRenderer")?,
                                "statusMap",
                            )?,
                            u.path(this, &["_data", "status"])?,
                        )?,
                        "label",
                    )?],
                )?,
            )?;
            u.set(
                u.get(this, "textFieldStatus")?,
                "textColor",
                u.get(
                    u.at(
                        u.get(
                            u.class("survarium.buttons.ClanInviteRenderer")?,
                            "statusMap",
                        )?,
                        u.path(this, &["_data", "status"])?,
                    )?,
                    "color",
                )?,
            )?;
        } else {
            u.set(this, "visible", Flag(false))?;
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
        u.send(
            u.get(this, "btnCancel")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onCancelClicked")?],
        )?;
        Ok(Undefined)
    }

    fn on_cancel_clicked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("cancel_player_clan_ivite"),
                u.path(this, &["_data", "id"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "statusMap",
            u.list(&[
                u.record(&[
                    ("label", u.text("clan_invite_accepted")),
                    ("color", Number(26112.0)),
                ]),
                u.record(&[
                    ("label", u.text("clan_invite_rejected")),
                    ("color", Number(10039349.0)),
                ]),
                u.record(&[
                    ("label", u.text("clan_invite_pending")),
                    ("color", Number(4934475.0)),
                ]),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod daily_drop_renderer {
    use super::*;
    pub const DAILY_DROP_RENDERER: Panel = Panel {
        name: "survarium.buttons.DailyDropRenderer",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("droppedItem", Kind::Reference),
            Field("progressIndicator", Kind::Reference),
            Field("progressIndicatorFull", Kind::Reference),
            Field("emptyBonusIcon", Kind::Reference),
            Field("completedButton", Kind::Reference),
            Field("textLabel", Kind::Reference),
            Field("backTexture", Kind::Reference),
            Write("data", set_data),
            Method("configUI", config_ui),
            Method("handleMouseRelease", handle_mouse_release),
            Method("handleMousePress", handle_mouse_press),
            Method("handleInput", handle_input),
            Method("drawBackGround", draw_back_ground),
            Method("draw", draw),
            Method("updateData", update_data),
        ],
        start: None,
        create: Some(build),
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "data",
            value,
        )?;
        if u.truth(value) {
            u.set(this, "selected", u.get(value, "selected")?)?;
        }
        u.send(this, "invalidateData", &[])?;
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
        u.set(
            this,
            "tooltipRendererName",
            u.text("SrvProfileTipRendererStyled"),
        )?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.send(
            u.get(this, "progressIndicator")?,
            "gotoAndStop",
            &[Number(3.0)],
        )?;
        Ok(Undefined)
    }

    fn handle_mouse_release(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn handle_mouse_press(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn handle_input(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn draw_back_ground(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let graphics = Value::arg(args, 0);

        let matrix = u.construct(u.class("Matrix")?, &[])?;
        u.send(
            matrix,
            "translate",
            &[
                Number((-(u.number(u.path(this, &["_data", "index"])?))) * (76.0)),
                Number(0.0),
            ],
        )?;
        u.send(graphics, "clear", &[])?;
        u.send(
            graphics,
            "beginBitmapFill",
            &[u.get(this, "backTexture")?, matrix, Flag(true), Flag(true)],
        )?;
        u.send(
            graphics,
            "drawRect",
            &[Number(0.0), Number(0.0), Number(76.0), Number(76.0)],
        )?;
        u.send(graphics, "endFill", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "draw",
            &[],
        )?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateData", &[])?;
        }
        Ok(Undefined)
    }

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "_data")?,
                "name",
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("daily_bonus_progress")],
                    )?,
                    u.text("\x0a"),
                    u.send(
                        u.class("survarium.Util")?,
                        "styledChar",
                        &[u.path(this, &["_data", "progress"])?, u.text("white")],
                    )?,
                    u.text("/"),
                    u.send(
                        u.class("survarium.Util")?,
                        "styledChar",
                        &[
                            u.path(this, &["_data", "progressRequired"])?,
                            u.text("gold"),
                        ],
                    )?,
                    u.text(" "),
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("daily_bonus_victories")],
                    )?,
                ]),
            )?;
            u.set(
                u.get(this, "textLabel")?,
                "textColor",
                if u.truth(u.path(this, &["_data", "last"])?) {
                    Number(15317048.0)
                } else {
                    if u.truth(u.get(this, "_selected")?) {
                        Number(16704178.0)
                    } else {
                        Number(15000804.0)
                    }
                },
            )?;
            u.set(
                u.get(this, "textLabel")?,
                "alpha",
                if u.truth(u.get(this, "_selected")?) {
                    Number(1.0)
                } else {
                    Number(0.7)
                },
            )?;
            u.set(
                u.get(this, "textLabel")?,
                "text",
                u.path(this, &["_data", "dayLabel"])?,
            )?;
            u.send(
                u.get(this, "progressIndicator")?,
                "gotoAndStop",
                &[Number(3.0)],
            )?;
            u.set(u.get(this, "progressIndicator")?, "alpha", Number(0.1))?;
            u.send(
                this,
                "drawBackGround",
                &[u.path(this, &["progressIndicator", "container", "graphics"])?],
            )?;
            if u.compare(
                u.path(this, &["_data", "progress"])?,
                Number(0.0),
                Comparison::Greater,
            ) {
                u.set(u.get(this, "progressIndicatorFull")?, "visible", Flag(true))?;
                u.send(
                    u.get(this, "progressIndicatorFull")?,
                    "gotoAndStop",
                    &[u.path(this, &["_data", "progress"])?],
                )?;
                u.send(
                    this,
                    "drawBackGround",
                    &[u.path(this, &["progressIndicatorFull", "container", "graphics"])?],
                )?;
            } else {
                u.send(
                    u.get(this, "progressIndicatorFull")?,
                    "gotoAndStop",
                    &[Number(1.0)],
                )?;
                u.set(
                    u.get(this, "progressIndicatorFull")?,
                    "visible",
                    Flag(false),
                )?;
            }
            if u.truth(u.get(this, "completedButton")?) {
                u.set(
                    u.get(this, "completedButton")?,
                    "visible",
                    u.path(this, &["_data", "completed"])?,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "backTexture",
            u.construct(u.class("BlueTexture")?, &[])?,
        )?;
        u.base_init(this, "scaleform.clik.controls.ListItemRenderer", &[])?;
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }
}

pub mod modificator_button {
    use super::*;
    pub const MODIFICATOR_BUTTON: Panel = Panel {
        name: "survarium.buttons.ModificatorButton",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("iconContainer", Kind::Reference),
            Field("_content", Kind::Reference),
            Write("content", set_content),
            Write("data", set_data),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: Some(build),
    };

    fn set_content(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.get(this, "_content")? == value {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_content")?)
            && u.truth(u.send(
                u.get(this, "iconContainer")?,
                "contains",
                &[u.get(this, "_content")?],
            )?)
        {
            u.send(
                u.get(this, "iconContainer")?,
                "removeChild",
                &[u.get(this, "_content")?],
            )?;
        }
        u.set(this, "_content", value)?;
        if u.get(this, "_content")?.missing() {
            return Ok(Undefined);
        }
        if !u.equals(u.get(this, "_content")?, this) {
            u.send(
                u.get(this, "iconContainer")?,
                "addChild",
                &[u.get(this, "_content")?],
            )?;
        }
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "data",
            value,
        )?;
        u.send(this, "invalidateData", &[])?;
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
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_data")?) {
            u.set(this, "content", u.path(this, &["_data", "icon"])?)?;
            if !u.path(this, &["_data", "state"])?.missing() {
                u.send(
                    this,
                    "gotoAndStop",
                    &[
                        if u.equals(u.path(this, &["_data", "state"])?, Flag(false)) {
                            Number(1.0)
                        } else {
                            Number(2.0)
                        },
                    ],
                )?;
            } else {
                u.send(this, "gotoAndStop", &[Number(1.0)])?;
            }
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.ListItemRenderer", &[])?;
        u.set(
            this,
            "_tooltipRenderer",
            u.class("SrvProfileTipRendererStyled")?,
        )?;
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }
}

pub mod modificator_list_renderer {
    use super::*;
    pub const MODIFICATOR_LIST_RENDERER: Panel = Panel {
        name: "survarium.buttons.ModificatorListRenderer",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("iconContainer", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("lockIcon", Kind::Reference),
            Field("_content", Kind::Reference),
            Field("labelWidth", Kind::Number),
            Field("labelScaleX", Kind::Number),
            Field("labelScaleY", Kind::Number),
            Write("content", set_content),
            Write("data", set_data),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: Some(build),
    };

    fn set_content(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.get(this, "_content")? == value {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_content")?)
            && u.truth(u.send(
                u.get(this, "iconContainer")?,
                "contains",
                &[u.get(this, "_content")?],
            )?)
        {
            u.send(
                u.get(this, "iconContainer")?,
                "removeChild",
                &[u.get(this, "_content")?],
            )?;
        }
        u.set(this, "_content", value)?;
        if u.get(this, "_content")?.missing() {
            return Ok(Undefined);
        }
        if !u.equals(u.get(this, "_content")?, this) {
            u.send(
                u.get(this, "iconContainer")?,
                "addChild",
                &[u.get(this, "_content")?],
            )?;
        }
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "data",
            value,
        )?;
        u.send(this, "invalidateData", &[])?;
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
        u.set(
            this,
            "labelWidth",
            u.path(this, &["textFieldLabel", "width"])?,
        )?;
        u.set(
            this,
            "labelScaleX",
            u.path(this, &["textFieldLabel", "scaleX"])?,
        )?;
        u.set(
            this,
            "labelScaleY",
            u.path(this, &["textFieldLabel", "scaleY"])?,
        )?;
        u.set(u.get(this, "textFieldLabel")?, "wordWrap", Flag(false))?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        if u.truth(u.get(this, "lockIcon")?) {
            u.set(u.get(this, "lockIcon")?, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let fit: Value;
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "updateText",
            &[],
        )?;
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "textFieldLabel")?,
                "scaleX",
                u.get(this, "labelScaleX")?,
            )?;
            u.set(
                u.get(this, "textFieldLabel")?,
                "text",
                u.path(this, &["_data", "label"])?,
            )?;
            fit = Number(u.number(if u.get(this, "owner")?.missing() {
                Number(1.0)
            } else {
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(1.0),
                        Number(
                            (u.number(u.get(this, "labelWidth")?))
                                / (u.number(u.path(this, &["textFieldLabel", "width"])?)),
                        ),
                    ],
                )?
            }));
            u.set(
                u.get(this, "textFieldLabel")?,
                "scaleX",
                Number((u.number(u.get(this, "labelScaleX")?)) * (u.number(fit))),
            )?;
            u.set(
                u.get(this, "textFieldLabel")?,
                "scaleY",
                Number((u.number(u.get(this, "labelScaleY")?)) * (u.number(fit))),
            )?;
            u.set(this, "content", u.path(this, &["_data", "icon"])?)?;
            u.set(
                this,
                "_tooltipRenderer",
                if u.truth(u.path(this, &["_data", "name"])?) {
                    u.class("SrvProfileTipRendererStyled")?
                } else {
                    Null
                },
            )?;
            u.set(
                u.path(this, &["iconContainer", "transform"])?,
                "colorTransform",
                u.construct(u.class("ColorTransform")?, &[])?,
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.ListItemRenderer", &[])?;
        let style_sheet = u.construct(u.class("StyleSheet")?, &[])?;
        let mut style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#b3ea97"))?;
        u.send(style_sheet, "setStyle", &[u.text("current"), style])?;
        style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#D79342"))?;
        u.send(style_sheet, "setStyle", &[u.text("yellow"), style])?;
        style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#5b6261"))?;
        u.send(style_sheet, "setStyle", &[u.text("gray"), style])?;
        style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#5b6261"))?;
        u.set(style, "size", Number(2.0))?;
        u.set(style, "fontSize", Number(2.0))?;
        u.send(style_sheet, "setStyle", &[u.text("small"), style])?;
        style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#87A816"))?;
        u.send(style_sheet, "setStyle", &[u.text("green"), style])?;
        style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#e9b838"))?;
        u.send(style_sheet, "setStyle", &[u.text("gold"), style])?;
        style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#960F0E"))?;
        u.send(style_sheet, "setStyle", &[u.text("red"), style])?;
        style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#BCCBCB"))?;
        u.send(style_sheet, "setStyle", &[u.text("white"), style])?;
        u.set(u.get(this, "textFieldLabel")?, "styleSheet", style_sheet)?;
        Ok(Undefined)
    }
}

pub mod skill_list_renderer {
    use super::*;
    pub const SKILL_LIST_RENDERER: Panel = Panel {
        name: "survarium.buttons.SkillListRenderer",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &["survarium.interfaces.ISkillRenderer"],
        shared: &[Field("LEVELS", Kind::Reference)],
        instance: &[
            Field("hoverSprite", Kind::Reference),
            Field("overSprite", Kind::Reference),
            Field("background", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldLevel", Kind::Reference),
            Field("skillProgressIndicator", Kind::Reference),
            Field("iconContainer", Kind::Reference),
            Field("lockSprite", Kind::Reference),
            Field("lockSpriteRed", Kind::Reference),
            Field("_perksIconsContainer", Kind::Reference),
            Field("_skillIcon", Kind::Reference),
            Field("_complete", Kind::Boolean),
            Field("_locked", Kind::Boolean),
            Field("_unlockable", Kind::Boolean),
            Write("enabled", set_enabled),
            Write("data", set_data),
            Method("showLock", show_lock),
            Write("unlockable", set_unlockable),
            Method("lock", lock),
            Method("updateDescription", update_description),
            Method("handleMouseRollOver", handle_mouse_roll_over),
            Method("handleMouseRollOut", handle_mouse_roll_out),
            Method("configUI", config_ui),
            Method("onSliderUpdate", on_slider_update),
            Method("takeBack", take_back),
            Method("draw", draw),
            Method("updateData", update_data),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "enabled",
            value,
        )?;
        u.set(
            u.get(this, "lockSprite")?,
            "visible",
            Flag(u.equals(u.get(this, "enabled")?, Flag(false))),
        )?;
        u.send(this, "updateDescription", &[])?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "data",
            value,
        )?;
        if (u.truth(value)) && (!u.get(value, "enabled")?.missing()) {
            u.set(this, "enabled", {
                let test = u.get(value, "enabled")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(!(u.truth(u.get(this, "_locked")?)))
                }
            })?;
        }
        u.send(this, "updateDescription", &[])?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn show_lock(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let show = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "lockSpriteRed")?, "visible", {
            let test = u.get(this, "_locked")?;
            if u.truth(test) { test } else { show }
        })?;
        Ok(Undefined)
    }

    fn set_unlockable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_unlockable", value)?;
        if (!(u.truth(u.get(this, "_unlockable")?)))
            && (u.truth(u.path(this, &["hoverSprite", "visible"])?))
        {
            u.set(u.get(this, "hoverSprite")?, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn lock(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let is_locked = Flag(u.truth(Value::arg(args, 0)));

        u.set(this, "_locked", is_locked)?;
        u.set(
            u.get(this, "lockSpriteRed")?,
            "visible",
            u.get(this, "_locked")?,
        )?;
        let mut data_enabled = Flag(true);
        if (u.truth(u.get(this, "_data")?)) && (!u.path(this, &["_data", "enabled"])?.missing()) {
            data_enabled = Flag(u.truth(u.path(this, &["_data", "enabled"])?));
        }
        u.set(this, "enabled", {
            let test = data_enabled;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(this, "_locked")?)))
            }
        })?;
        Ok(Undefined)
    }

    fn update_description(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "_data")?,
                "description_1",
                u.path(this, &["_data", "name"])?,
            )?;
            if u.is(
                u.path(this, &["_data", "description_2"])?,
                u.class("Array")?,
            ) {
                u.set(
                    u.get(this, "_data")?,
                    "description_2_string",
                    u.at(
                        u.path(this, &["_data", "description_2"])?,
                        u.path(this, &["_data", "newValue"])?,
                    )?,
                )?;
            } else {
                u.set(u.get(this, "_data")?, "description_2_string", Null)?;
            }
            if (u.compare(
                Number(f64::from(u.int(u.path(this, &["_data", "newSetValue"])?))),
                Number(0.0),
                Comparison::Greater,
            )) && (!u.path(this, &["_data", "setTip"])?.missing())
            {
                u.set(
                    u.get(this, "_data")?,
                    "description_2_string",
                    u.add(&[
                        if !u.path(this, &["_data", "description_2_string"])?.missing() {
                            u.plus(
                                u.path(this, &["_data", "description_2_string"])?,
                                u.text("\x0a\x0a"),
                            )
                        } else {
                            u.text("")
                        },
                        u.text("<green>"),
                        u.path(this, &["_data", "setTip"])?,
                        u.text("</green>"),
                    ]),
                )?;
            }
        }
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn handle_mouse_roll_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "handleMouseRollOver",
            &[event],
        )?;
        u.set(u.get(this, "hoverSprite")?, "visible", {
            let test = {
                let test = {
                    let test = u.get(this, "enabled")?;
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!(u.truth(u.get(this, "_complete")?)))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(!(u.truth(u.get(this, "_locked")?)))
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.get(this, "_unlockable")?
            }
        })?;
        u.set(u.get(this, "overSprite")?, "visible", {
            let test = u.get(this, "enabled")?;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(this, "_locked")?)))
            }
        })?;
        u.send(
            u.get(this, "background")?,
            "gotoAndStop",
            &[if u.truth(u.get(this, "enabled")?) {
                Number(2.0)
            } else {
                Number(1.0)
            }],
        )?;
        if ((u.truth(u.get(this, "_data")?)) && (u.truth(u.path(this, &["_data", "antiskills"])?)))
            && (!(u.truth(u.get(this, "_locked")?)))
        {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("showAntiskills"), Flag(true)])?],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_roll_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "handleMouseRollOut",
            &[event],
        )?;
        u.set(u.get(this, "hoverSprite")?, "visible", Flag(false))?;
        u.set(u.get(this, "overSprite")?, "visible", Flag(false))?;
        u.send(u.get(this, "background")?, "gotoAndStop", &[Number(1.0)])?;
        if ((u.truth(u.get(this, "_data")?)) && (u.truth(u.path(this, &["_data", "antiskills"])?)))
            && (!(u.truth(u.get(this, "_locked")?)))
        {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("hideAntiskills"), Flag(true)])?],
            )?;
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
        u.send(u.get(this, "background")?, "gotoAndStop", &[Number(1.0)])?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(u.get(this, "hoverSprite")?, "visible", Flag(false))?;
        u.set(u.get(this, "overSprite")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "lockSpriteRed")?,
            "visible",
            u.get(this, "_locked")?,
        )?;
        u.send(
            u.get(this, "skillProgressIndicator")?,
            "registerRenderer",
            &[u.class("SkillProgressIcon")?],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onSliderUpdate")?,
            ],
        )?;
        u.set(this, "tooltipRendererName", u.text("SrvPerkTipRenderer"))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(this, "constraintsDisabled", Flag(true))?;
        u.set(
            this,
            "_perksIconsContainer",
            u.construct(u.class("PerkIconContainer")?, &[])?,
        )?;
        u.send(
            u.get(this, "_perksIconsContainer")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.send(
            u.path(this, &["_perksIconsContainer", "icons"])?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.send(
            u.get(this, "iconContainer")?,
            "addChildAt",
            &[
                u.get(this, "_perksIconsContainer")?,
                Number((u.number(u.path(this, &["iconContainer", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.set(
            this,
            "_skillIcon",
            u.construct(u.class("survarium.char.SkillIcon069")?, &[])?,
        )?;
        u.set(u.get(this, "_skillIcon")?, "name", u.text("skillIcon069"))?;
        let bounds = u.send(
            u.get(this, "_perksIconsContainer")?,
            "getBounds",
            &[u.get(this, "iconContainer")?],
        )?;
        u.set(
            u.get(this, "_skillIcon")?,
            "x",
            u.plus(
                u.get(bounds, "x")?,
                Number((u.number(u.get(bounds, "width")?)) / (2.0)),
            ),
        )?;
        u.set(
            u.get(this, "_skillIcon")?,
            "y",
            u.plus(
                u.get(bounds, "y")?,
                Number((u.number(u.get(bounds, "height")?)) / (2.0)),
            ),
        )?;
        u.set(
            u.get(this, "_skillIcon")?,
            "scaleX",
            u.set(
                u.get(this, "_skillIcon")?,
                "scaleY",
                Number(
                    (u.number(u.send(
                        u.class("Math")?,
                        "min",
                        &[u.get(bounds, "width")?, u.get(bounds, "height")?],
                    )?)) / (34.0),
                ),
            )?,
        )?;
        u.send(
            u.get(this, "iconContainer")?,
            "addChildAt",
            &[
                u.get(this, "_skillIcon")?,
                Number((u.number(u.path(this, &["iconContainer", "numChildren"])?)) - (1.0)),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_slider_update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if ((((u.truth(u.get(this, "enabled")?)) && (u.truth(u.get(this, "data")?)))
            && (!(u.truth(u.send(this, "isInvalid", &[u.text("data")])?))))
            && (!(u.truth(u.get(this, "_locked")?))))
            && (!(u.truth(u.path(this, &["lockSpriteRed", "visible"])?)))
        {
            if u.equals(u.get(event, "buttonIdx")?, Number(0.0)) {
                if (!(u.truth(u.get(this, "_complete")?))) && (u.truth(u.get(this, "_unlockable")?))
                {
                    {
                        let target_obj = u.get(this, "skillProgressIndicator")?;
                        u.set(
                            target_obj,
                            "value",
                            u.plus(u.get(target_obj, "value")?, Number(1.0)),
                        )?
                    };
                    u.set(
                        u.get(this, "_data")?,
                        "newValue",
                        u.path(this, &["skillProgressIndicator", "value"])?,
                    )?;
                }
                u.send(
                    this,
                    "dispatchEvent",
                    &[u.construct(u.class("Event")?, &[u.text("skillUpdate"), Flag(true)])?],
                )?;
                u.send(this, "updateDescription", &[])?;
            } else if u.compare(
                u.path(this, &["_data", "newValue"])?,
                Number(0.0),
                Comparison::Greater,
            ) {
                u.send(
                    this,
                    "dispatchEvent",
                    &[u.construct(u.class("Event")?, &[u.text("skillTakeBack"), Flag(true)])?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn take_back(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        {
            let target_obj = u.get(this, "skillProgressIndicator")?;
            u.set(
                target_obj,
                "value",
                Number((u.number(u.get(target_obj, "value")?)) - (1.0)),
            )?
        };
        u.set(
            u.get(this, "_data")?,
            "newValue",
            u.path(this, &["skillProgressIndicator", "value"])?,
        )?;
        u.set(u.get(this, "hoverSprite")?, "visible", Flag(true))?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("skillUpdate"), Flag(true)])?],
        )?;
        u.send(this, "updateDescription", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateData", &[])?;
        }
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "draw",
            &[],
        )?;
        Ok(Undefined)
    }

    fn update_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let current_value: Value;
        let max_value: Value;
        u.set(this, "mouseChildren", Flag(true))?;
        u.set(this, "visible", Flag(!u.get(this, "_data")?.missing()))?;
        if u.truth(u.get(this, "_data")?) {
            current_value = Number(f64::from(
                u.int(u.path(this, &["_data", "newValue"])?) as u32
            ));
            u.set(
                u.get(this, "textFieldLabel")?,
                "text",
                u.path(this, &["_data", "name"])?,
            )?;
            u.set(
                u.get(this, "textFieldLevel")?,
                "text",
                u.at(
                    u.get(u.class("survarium.buttons.SkillListRenderer")?, "LEVELS")?,
                    Number((u.number(u.path(this, &["_data", "level"])?)) - (1.0)),
                )?,
            )?;
            u.set(
                u.get(this, "skillProgressIndicator")?,
                "minimum",
                Number(0.0),
            )?;
            u.set(
                u.get(this, "skillProgressIndicator")?,
                "visible",
                Flag(true),
            )?;
            max_value = Number(f64::from(u.int(u.path(this, &["_data", "maxValue"])?)));
            u.set(this, "_complete", Flag(u.equals(max_value, current_value)))?;
            if (u.truth(u.path(this, &["hoverSprite", "visible"])?))
                && (u.truth(u.get(this, "_complete")?))
            {
                u.set(u.get(this, "hoverSprite")?, "visible", Flag(false))?;
            }
            u.set(u.get(this, "skillProgressIndicator")?, "maximum", max_value)?;
            u.set(
                u.get(this, "skillProgressIndicator")?,
                "setRanks",
                Number(f64::from(u.int(u.path(this, &["_data", "newSetValue"])?))),
            )?;
            u.set(
                u.get(this, "skillProgressIndicator")?,
                "value",
                current_value,
            )?;
            u.set(
                u.get(this, "skillProgressIndicator")?,
                "enabled",
                u.get(this, "enabled")?,
            )?;
            u.send(
                u.get(this, "skillProgressIndicator")?,
                "invalidateData",
                &[],
            )?;
            u.send(u.get(this, "skillProgressIndicator")?, "validateNow", &[])?;
            u.send(
                u.path(this, &["background", "sprite"])?,
                "gotoAndStop",
                &[u.plus(u.path(this, &["_data", "branch"])?, Number(1.0))],
            )?;
            u.set(
                u.get(this, "_skillIcon")?,
                "visible",
                u.send(
                    u.get(this, "_skillIcon")?,
                    "show",
                    &[u.path(this, &["_data", "id"])?],
                )?,
            )?;
            u.set(
                u.get(this, "_perksIconsContainer")?,
                "visible",
                Flag(!(u.truth(u.path(this, &["_skillIcon", "visible"])?))),
            )?;
            if !(u.truth(u.path(this, &["_skillIcon", "visible"])?)) {
                u.send(
                    u.get(this, "_perksIconsContainer")?,
                    "gotoAndStop",
                    &[u.plus(u.path(this, &["_data", "branch"])?, Number(1.0))],
                )?;
                u.send(
                    u.path(this, &["_perksIconsContainer", "icons"])?,
                    "gotoAndStop",
                    &[u.plus(u.path(this, &["_data", "icon"])?, Number(1.0))],
                )?;
            }
            if u.truth(u.get(this, "enabled")?) {
                u.set(
                    u.get(this, "_perksIconsContainer")?,
                    "alpha",
                    if u.compare(current_value, Number(0.0), Comparison::Greater) {
                        Number(1.0)
                    } else {
                        Number(0.4)
                    },
                )?;
                u.set(u.get(this, "skillProgressIndicator")?, "alpha", Number(1.0))?;
            } else {
                u.set(u.get(this, "_perksIconsContainer")?, "alpha", Number(0.6))?;
                u.set(
                    u.get(this, "skillProgressIndicator")?,
                    "alpha",
                    u.path(this, &["_perksIconsContainer", "alpha"])?,
                )?;
            }
            u.set(
                u.get(this, "_skillIcon")?,
                "alpha",
                u.path(this, &["_perksIconsContainer", "alpha"])?,
            )?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "LEVELS",
            u.list(&[
                u.text("I"),
                u.text("II"),
                u.text("III"),
                u.text("IV"),
                u.text("V"),
                u.text("VI"),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod tab_toggle_button {
    use super::*;
    pub const TAB_TOGGLE_BUTTON: Panel = Panel {
        name: "survarium.buttons.TabToggleButton",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("container", Kind::Reference),
            Field("icon", Kind::Reference),
            Field("_iconY", Kind::Int),
            Method("configUI", config_ui),
            Write("data", set_data),
            Method("changeFocus", change_focus),
            Method("draw", draw),
            Method("getLabel", get_label),
            Method("updateText", update_text),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "configUI", &[])?;
        u.set(this, "constraintsDisabled", Flag(true))?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.send(u.get(this, "constraints")?, "removeAllElements", &[])?;
        if u.truth(u.get(this, "icon")?) {
            u.set(this, "_iconY", u.path(this, &["icon", "y"])?)?;
        }
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.base_set(this, "survarium.buttons.ButtonClick", "data", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let frame_label: Value;
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        if u.get(this, "_focusIndicator")?.missing() {
            u.send(
                this,
                "setState",
                &[if u.truth(u.get(this, "_mouseOver")?) {
                    u.text("over")
                } else {
                    u.text("out")
                }],
            )?;
            if (u.truth(u.get(this, "_pressedByKeyboard")?))
                && (!(u.truth(u.get(this, "_focused")?)))
            {
                u.set(this, "_pressedByKeyboard", Flag(false))?;
            }
        } else {
            if u.equals(
                u.path(this, &["_focusIndicator", "totalframes"])?,
                Number(1.0),
            ) {
                u.set(
                    u.get(this, "_focusIndicator")?,
                    "visible",
                    Flag(u.compare(u.get(this, "_focused")?, Number(0.0), Comparison::Greater)),
                )?;
            } else {
                frame_label = u.coerce(
                    u.plus(u.text("state"), u.get(this, "_focused")?),
                    Kind::String,
                );
                if u.truth(u.at(u.get(this, "_focusIndicatorLabelHash")?, frame_label)?) {
                    u.set(
                        this,
                        "_newFocusIndicatorFrame",
                        u.plus(u.text("state"), u.get(this, "_focused")?),
                    )?;
                } else {
                    u.set(
                        this,
                        "_newFocusIndicatorFrame",
                        if (u.truth(u.get(this, "_focused")?))
                            || (u.truth(u.get(this, "_displayFocus")?))
                        {
                            u.text("show")
                        } else {
                            u.text("hide")
                        },
                    )?;
                }
                u.send(this, "invalidateState", &[])?;
            }
            if (u.truth(u.get(this, "_pressedByKeyboard")?))
                && (!(u.truth(u.get(this, "_focused")?)))
            {
                u.send(this, "setState", &[u.text("kb_release")])?;
                u.set(this, "_pressedByKeyboard", Flag(false))?;
            }
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((u.truth(u.get(this, "_data")?))
            && (u.truth(u.send(this, "isInvalid", &[u.text("data")])?)))
            && (!u.path(this, &["_data", "enabled"])?.missing())
        {
            u.set(this, "enabled", u.path(this, &["_data", "enabled"])?)?;
        }
        u.base_send(this, "survarium.buttons.ButtonClick", "draw", &[])?;
        Ok(Undefined)
    }

    fn get_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.path(this, &["_data", "index"])?.missing() {
                u.send(
                    u.string(u.path(this, &["_data", "name"])?),
                    "toUpperCase",
                    &[],
                )?
            } else {
                u.string(u.path(this, &["_data", "name"])?)
            },
            Kind::String,
        ))
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let tint: Value;
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        let new_label = u.coerce(u.send(this, "getLabel", &[])?, Kind::String);
        if !u.equals(u.path(this, &["textField", "text"])?, new_label) {
            u.set(u.get(this, "textField")?, "text", new_label)?;
        }
        u.send(
            u.get(this, "icon")?,
            "gotoAndStop",
            &[u.path(this, &["_data", "icon"])?],
        )?;
        u.set(
            u.get(this, "icon")?,
            "y",
            if u.equals(u.get(this, "_state")?, u.text("down")) {
                u.plus(u.get(this, "_iconY")?, Number(1.0))
            } else {
                u.get(this, "_iconY")?
            },
        )?;
        if !(u.truth(u.get(this, "enabled")?)) {
            u.set(
                u.path(this, &["icon", "transform"])?,
                "colorTransform",
                Null,
            )?;
            u.set(u.get(this, "icon")?, "alpha", Number(0.7))?;
        } else if (u.equals(u.get(this, "_state")?, u.text("down")))
            || (u.truth(u.get(this, "selected")?))
            || (u.equals(u.get(this, "_state")?, u.text("over")))
        {
            u.set(u.get(this, "icon")?, "alpha", Number(1.0))?;
            tint = u.construct(
                u.class("ColorTransform")?,
                &[Number(2.4), Number(2.4), Number(2.4)],
            )?;
            u.set(
                u.path(this, &["icon", "transform"])?,
                "colorTransform",
                tint,
            )?;
        } else {
            tint = u.construct(
                u.class("ColorTransform")?,
                &[Number(2.0), Number(2.0), Number(2.0)],
            )?;
            u.set(
                u.path(this, &["icon", "transform"])?,
                "colorTransform",
                tint,
            )?;
            u.set(u.get(this, "icon")?, "alpha", Number(0.7))?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.set(this, "preventAutosizing", Flag(true))?;
        Ok(Undefined)
    }
}
