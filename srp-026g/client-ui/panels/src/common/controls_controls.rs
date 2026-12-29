use super::*;

pub mod button {
    use super::*;
    pub const BUTTON: Panel = Panel {
        name: "scaleform.clik.controls.Button",
        base: "scaleform.clik.controls.ToolTip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("lockDragStateChange", Kind::Boolean),
            Field("repeatDelay", Kind::Number),
            Field("repeatInterval", Kind::Number),
            Field("constraintsDisabled", Kind::Boolean),
            Field("allowDeselect", Kind::Boolean),
            Field("preventAutosizing", Kind::Boolean),
            Field("_toggle", Kind::Boolean),
            Field("_label", Kind::String),
            Field("_state", Kind::String),
            Field("_group", Kind::Reference),
            Field("_groupName", Kind::String),
            Field("_selected", Kind::Boolean),
            Field("_autoRepeat", Kind::Boolean),
            Field("_autoSize", Kind::String),
            Field("_pressedByKeyboard", Kind::Boolean),
            Field("_isRepeating", Kind::Boolean),
            Field("_owner", Kind::Reference),
            Field("_stateMap", Kind::Reference),
            Field("_newFrame", Kind::String),
            Field("_newFocusIndicatorFrame", Kind::String),
            Field("_repeatTimer", Kind::Reference),
            Field("_mouseDown", Kind::Int),
            Field("_focusIndicatorLabelHash", Kind::Reference),
            Field("_autoRepeatEvent", Kind::Reference),
            Field("textField", Kind::Reference),
            Field("defaultTextFormat", Kind::Reference),
            Field("_focusIndicator", Kind::Reference),
            Field("statesDefault", Kind::Reference),
            Field("statesSelected", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Read("data", get_data),
            Write("data", set_data),
            Read("autoRepeat", get_auto_repeat),
            Write("autoRepeat", set_auto_repeat),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("toggle", get_toggle),
            Write("toggle", set_toggle),
            Read("owner", get_owner),
            Write("owner", set_owner),
            Read("state", get_state),
            Read("selected", get_selected),
            Write("selected", set_selected),
            Read("group", get_group),
            Write("group", set_group),
            Read("groupName", get_group_name),
            Write("groupName", set_group_name),
            Read("label", get_label),
            Write("label", set_label),
            Read("autoSize", get_auto_size),
            Write("autoSize", set_auto_size),
            Read("focusIndicator", get_focus_indicator),
            Write("focusIndicator", set_focus_indicator),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("addToAutoGroup", add_to_auto_group),
            Method("checkOwnerFocused", check_owner_focused),
            Method("calculateWidth", calculate_width),
            Method("alignForAutoSize", align_for_auto_size),
            Method("updateText", update_text),
            Method("changeFocus", change_focus),
            Method("handleMouseRollOver", handle_mouse_roll_over),
            Method("handleMouseRollOut", handle_mouse_roll_out),
            Method("handleMousePress", handle_mouse_press),
            Method("handleMouseRelease", handle_mouse_release),
            Method("handleReleaseOutside", handle_release_outside),
            Method("handlePress", handle_press),
            Method("handleRelease", handle_release),
            Method("handleClick", handle_click),
            Method("beginRepeat", begin_repeat),
            Method("handleRepeat", handle_repeat),
            Method("setState", set_state),
            Method("getStatePrefixes", get_state_prefixes),
            Method("updateAfterStateChange", update_after_state_change),
        ],
        start: None,
        create: Some(build),
    };

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.set(
                this,
                "constraints",
                u.construct(
                    u.class("scaleform.clik.utils.Constraints")?,
                    &[this, u.text("counterScale")],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "initialize", &[])?;
        u.set(this, "tabEnabled", Flag(true))?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        Ok(Undefined)
    }

    fn get_auto_repeat(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_autoRepeat")?)))
    }

    fn set_auto_repeat(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_autoRepeat", value)?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.controls.ToolTip",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.ToolTip", "enabled", value)?;
        u.set(this, "mouseChildren", Flag(false))?;
        let state: Value =
            if u.truth(u.base_get(this, "scaleform.clik.controls.ToolTip", "enabled")?) {
                u.coerce(
                    if (u.get(this, "_focusIndicator")?.missing())
                        && ((u.truth(u.get(this, "_displayFocus")?))
                            || (u.truth(u.get(this, "_focused")?)))
                    {
                        u.text("over")
                    } else {
                        u.text("up")
                    },
                    Kind::String,
                )
            } else {
                u.text("disabled")
            };
        u.send(this, "setState", &[state])?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.ToolTip", "focusable", value)?;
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

    fn get_owner(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_owner")
    }

    fn set_owner(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_owner", value)?;
        Ok(Undefined)
    }

    fn get_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_state")?, Kind::String))
    }

    fn get_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_selected")?)))
    }

    fn set_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        let df: Value;
        if u.equals(u.get(this, "_selected")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_selected", value)?;
        if u.truth(u.get(this, "enabled")?) {
            if !(u.truth(u.get(this, "_focused")?)) {
                u.send(this, "setState", &[u.text("toggle")])?;
            } else if (u.truth(u.get(this, "_pressedByKeyboard")?))
                && (!u.get(this, "_focusIndicator")?.missing())
            {
                u.send(this, "setState", &[u.text("kb_selecting")])?;
            } else {
                u.send(this, "setState", &[u.text("selecting")])?;
            }
            if u.truth(u.get(this, "owner")?) {
                df = Flag(u.truth({
                    let test = {
                        let test = u.get(this, "_selected")?;
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(!u.get(this, "owner")?.missing())
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        u.send(this, "checkOwnerFocused", &[])?
                    }
                }));
                u.send(
                    this,
                    "setState",
                    &[
                        if (u.truth(df)) && (u.get(this, "_focusIndicator")?.missing()) {
                            u.text("selecting")
                        } else {
                            u.text("toggle")
                        },
                    ],
                )?;
                u.set(this, "displayFocus", df)?;
            }
        } else {
            u.send(this, "setState", &[u.text("disabled")])?;
        }
        u.send(this, "validateNow", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "SELECT")?])?],
        )?;
        Ok(Undefined)
    }

    fn get_group(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_group")
    }

    fn set_group(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !u.get(this, "_group")?.missing() {
            u.send(u.get(this, "_group")?, "removeButton", &[this])?;
        }
        u.set(this, "_group", value)?;
        if !u.get(this, "_group")?.missing() {
            u.send(u.get(this, "_group")?, "addButton", &[this])?;
        }
        Ok(Undefined)
    }

    fn get_group_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_groupName")?, Kind::String))
    }

    fn set_group_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if (u.truth(u.get(this, "_inspector")?)) && (u.equals(value, u.text(""))) {
            return Ok(Undefined);
        }
        if u.equals(u.get(this, "_groupName")?, value) {
            return Ok(Undefined);
        }
        if !value.missing() {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ADDED")?,
                    u.get(this, "addToAutoGroup")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "REMOVED")?,
                    u.get(this, "addToAutoGroup")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        } else {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ADDED")?,
                    u.get(this, "addToAutoGroup")?,
                    Flag(false),
                ],
            )?;
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "REMOVED")?,
                    u.get(this, "addToAutoGroup")?,
                    Flag(false),
                ],
            )?;
        }
        u.set(this, "_groupName", value)?;
        u.send(this, "addToAutoGroup", &[Null])?;
        Ok(Undefined)
    }

    fn get_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_label")?, Kind::String))
    }

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(u.get(this, "_label")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_label", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_auto_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_autoSize")?, Kind::String))
    }

    fn set_auto_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(value, u.get(this, "_autoSize")?) {
            return Ok(Undefined);
        }
        u.set(this, "_autoSize", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_focus_indicator(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_focusIndicator")
    }

    fn set_focus_indicator(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_focusIndicatorLabelHash", Null)?;
        u.set(this, "_focusIndicator", value)?;
        u.set(
            this,
            "_focusIndicatorLabelHash",
            u.send(
                u.class("scaleform.clik.core.UIComponent")?,
                "generateLabelHash",
                &[u.get(this, "_focusIndicator")?],
            )?,
        )?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        let index = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "navEquivalent")?;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "ENTER")?
            {
                0
            } else {
                1
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyDown")) {
                    u.send(this, "handlePress", &[index])?;
                    u.set(event, "handled", Flag(true))?;
                } else if u.equals(u.get(details, "value")?, u.text("keyUp"))
                    && u.truth(u.get(this, "_pressedByKeyboard")?)
                {
                    u.send(this, "handleRelease", &[index])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK Button "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textField"),
                    u.get(this, "textField")?,
                    u.get(u.class("scaleform.clik.utils.Constraints")?, "ALL")?,
                ],
            )?;
        }
        u.base_send(this, "scaleform.clik.controls.ToolTip", "configUI", &[])?;
        u.set(this, "tabEnabled", {
            let test = {
                let test = u.get(this, "_focusable")?;
                if !u.truth(test) {
                    test
                } else {
                    u.get(this, "enabled")?
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.get(this, "tabEnabled")?
            }
        })?;
        u.set(
            this,
            "mouseChildren",
            u.set(this, "tabChildren", Flag(false))?,
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "handleMouseRollOver")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "handleMouseRollOut")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "handleMousePress")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "handleMouseRelease")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "handleMouseRelease")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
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
        if ((!u.get(this, "_focusIndicator")?.missing()) && (!(u.truth(u.get(this, "_focused")?))))
            && (u.equals(
                u.path(this, &["_focusIndicator", "totalFrames"])?,
                Number(1.0),
            ))
        {
            u.set(u.get(this, "focusIndicator")?, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "draw", &[])?;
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
                    &[u.get(this, "_width")?, u.get(this, "_height")?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn add_to_auto_group(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "parent")?.missing() {
            u.set(this, "group", Null)?;
            return Ok(Undefined);
        }
        let g = u.send(
            u.class("scaleform.clik.controls.ButtonGroup")?,
            "getGroup",
            &[u.get(this, "_groupName")?, u.get(this, "parent")?],
        )?;
        if u.equals(g, u.get(this, "group")?) {
            return Ok(Undefined);
        }
        u.set(this, "group", g)?;
        Ok(Undefined)
    }

    fn check_owner_focused(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let owner_focus_target: Value;
        let mut owner_focused = Flag(false);
        if !u.get(this, "owner")?.missing() {
            owner_focused = Flag(!u.equals(u.path(this, &["_owner", "focused"])?, Number(0.0)));
            if u.equals(owner_focused, Number(0.0)) {
                owner_focus_target = u.path(this, &["_owner", "focusTarget"])?;
                if !owner_focus_target.missing() {
                    owner_focused = Flag(!u.equals(owner_focus_target, Number(0.0)));
                }
            }
        }
        Ok(Flag(u.truth(owner_focused)))
    }

    fn calculate_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let element: Value;
        let mut w = Number(u.number(u.get(this, "actualWidth")?));
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            element = u.send(
                u.get(this, "constraints")?,
                "getElement",
                &[u.text("textField")],
            )?;
            w = Number(u.number(u.send(
                u.class("Math")?,
                "ceil",
                &[u.add(&[
                    u.path(this, &["textField", "textWidth"])?,
                    u.get(element, "left")?,
                    u.get(element, "right")?,
                    Number(5.0),
                ])],
            )?));
        }
        Ok(Number(u.number(w)))
    }

    fn align_for_auto_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let old_right: Value;
        let old_center: Value;
        if ((!(u.truth(u.get(this, "initialized")?)))
            || (u.equals(
                u.get(this, "_autoSize")?,
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            )))
            || (u.get(this, "textField")?.missing())
        {
            return Ok(Undefined);
        }
        let old_width = Number(u.number(u.get(this, "_width")?));
        let new_width =
            Number(u.number(u.set(this, "_width", u.send(this, "calculateWidth", &[])?)?));
        'choice1: {
            let case_value = u.get(this, "_autoSize")?;
            let choice = if case_value == u.get(u.class("TextFieldAutoSize")?, "RIGHT")? {
                0
            } else if case_value == u.get(u.class("TextFieldAutoSize")?, "CENTER")? {
                1
            } else {
                2
            };
            if choice == 0 {
                old_right = Number(u.number(u.plus(u.get(this, "x")?, old_width)));
                u.set(
                    this,
                    "x",
                    Number((u.number(old_right)) - (u.number(new_width))),
                )?;
                break 'choice1;
            }
            if choice <= 1 {
                old_center = Number(
                    u.number(u.plus(u.get(this, "x")?, Number((u.number(old_width)) * (0.5)))),
                );
                u.set(
                    this,
                    "x",
                    Number((u.number(old_center)) - ((u.number(new_width)) * (0.5))),
                )?;
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!u.get(this, "_label")?.missing()) && (!u.get(this, "textField")?.missing()) {
            u.set(u.get(this, "textField")?, "text", u.get(this, "_label")?)?;
        }
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let focus_frame: Value;
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        if u.get(this, "_focusIndicator")?.missing() {
            u.send(
                this,
                "setState",
                &[
                    if (u.truth(u.get(this, "_focused")?))
                        || (u.truth(u.get(this, "_displayFocus")?))
                    {
                        u.text("over")
                    } else {
                        u.text("out")
                    },
                ],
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
                focus_frame = u.coerce(
                    u.plus(u.text("state"), u.get(this, "_focused")?),
                    Kind::String,
                );
                if u.truth(u.at(u.get(this, "_focusIndicatorLabelHash")?, focus_frame)?) {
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

    fn handle_mouse_roll_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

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
            if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
                if !u.get(this, "_focusIndicator")?.missing() {
                    u.send(this, "setState", &[u.text("over")])?;
                }
            } else {
                u.send(this, "setState", &[u.text("over")])?;
            }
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
            if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
                u.send(
                    this,
                    "setState",
                    &[if u.get(this, "_focusIndicator")?.missing() {
                        u.text("release")
                    } else {
                        u.text("kb_release")
                    }],
                )?;
            } else {
                u.send(this, "setState", &[u.text("out")])?;
            }
        } else {
            if !(u.truth(u.get(this, "enabled")?)) {
                return Ok(Undefined);
            }
            if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
                if !u.get(this, "_focusIndicator")?.missing() {
                    u.send(this, "setState", &[u.text("out")])?;
                }
            } else {
                u.send(this, "setState", &[u.text("out")])?;
            }
        }
        Ok(Undefined)
    }

    fn handle_mouse_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let sf_button_event: Value;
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
        u.set(
            this,
            "_mouseDown",
            Number(f64::from(
                u.int(u.get(this, "_mouseDown")?)
                    | u.int(Number(f64::from(
                        (1_i32).wrapping_shl(u.int(mouse_idx) as u32),
                    ))),
            )),
        )?;
        if u.truth(u.get(this, "enabled")?) {
            u.send(this, "setState", &[u.text("down")])?;
            if (u.truth(u.get(this, "autoRepeat")?)) && (u.get(this, "_repeatTimer")?.missing()) {
                u.set(
                    this,
                    "_autoRepeatEvent",
                    u.construct(
                        u.class("scaleform.clik.events.ButtonEvent")?,
                        &[
                            u.text("buttonClick"),
                            Flag(true),
                            Flag(false),
                            mouse_idx,
                            btn_idx,
                            Flag(false),
                            Flag(true),
                        ],
                    )?,
                )?;
                u.set(
                    this,
                    "_repeatTimer",
                    u.construct(
                        u.class("Timer")?,
                        &[u.get(this, "repeatDelay")?, Number(1.0)],
                    )?,
                )?;
                u.send(
                    u.get(this, "_repeatTimer")?,
                    "addEventListener",
                    &[
                        u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                        u.get(this, "beginRepeat")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
                u.send(u.get(this, "_repeatTimer")?, "start", &[])?;
            }
            sf_button_event = u.construct(
                u.class("scaleform.clik.events.ButtonEvent")?,
                &[
                    u.text("buttonPress"),
                    Flag(true),
                    Flag(false),
                    mouse_idx,
                    btn_idx,
                    Flag(false),
                    Flag(false),
                ],
            )?;
            u.send(this, "dispatchEvent", &[sf_button_event])?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_release(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let sf_button_event: Value;
        u.set(this, "_autoRepeatEvent", Null)?;
        if !(u.truth(u.get(this, "enabled")?)) {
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
        u.send(this, "handleClick", &[mouse_idx])?;
        if !(u.truth(u.get(this, "_isRepeating")?)) {
            sf_button_event = u.construct(
                u.class("scaleform.clik.events.ButtonEvent")?,
                &[
                    u.text("buttonClick"),
                    Flag(true),
                    Flag(false),
                    mouse_idx,
                    btn_idx,
                    Flag(false),
                    Flag(false),
                ],
            )?;
            u.send(this, "dispatchEvent", &[sf_button_event])?;
        }
        u.set(this, "_isRepeating", Flag(false))?;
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
        if u.truth(u.get(this, "lockDragStateChange")?) {
            if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
                u.send(
                    this,
                    "setState",
                    &[if u.get(this, "focusIndicator")?.missing() {
                        u.text("release")
                    } else {
                        u.text("kb_release")
                    }],
                )?;
            } else {
                u.send(this, "setState", &[u.text("kb_release")])?;
            }
        }
        Ok(Undefined)
    }

    fn handle_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let controller_index = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(0.0))) as u32,
        ));

        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        u.set(this, "_pressedByKeyboard", Flag(true))?;
        u.send(
            this,
            "setState",
            &[if u.get(this, "_focusIndicator")?.missing() {
                u.text("down")
            } else {
                u.text("kb_down")
            }],
        )?;
        if (u.truth(u.get(this, "autoRepeat")?)) && (u.get(this, "_repeatTimer")?.missing()) {
            u.set(
                this,
                "_autoRepeatEvent",
                u.construct(
                    u.class("scaleform.clik.events.ButtonEvent")?,
                    &[
                        u.text("buttonClick"),
                        Flag(true),
                        Flag(false),
                        controller_index,
                        Number(0.0),
                        Flag(true),
                        Flag(true),
                    ],
                )?,
            )?;
            u.set(
                this,
                "_repeatTimer",
                u.construct(
                    u.class("Timer")?,
                    &[u.get(this, "repeatDelay")?, Number(1.0)],
                )?,
            )?;
            u.send(
                u.get(this, "_repeatTimer")?,
                "addEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "beginRepeat")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(u.get(this, "_repeatTimer")?, "start", &[])?;
        }
        let sf_event = u.construct(
            u.class("scaleform.clik.events.ButtonEvent")?,
            &[
                u.text("buttonPress"),
                Flag(true),
                Flag(false),
                controller_index,
                Number(0.0),
                Flag(true),
                Flag(false),
            ],
        )?;
        u.send(this, "dispatchEvent", &[sf_event])?;
        Ok(Undefined)
    }

    fn handle_release(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let controller_index = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(0.0))) as u32,
        ));
        let sf_event: Value;
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "setState",
            &[if u.get(this, "focusIndicator")?.missing() {
                u.text("release")
            } else {
                u.text("kb_release")
            }],
        )?;
        if u.truth(u.get(this, "_repeatTimer")?) {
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
        u.send(this, "handleClick", &[controller_index])?;
        u.set(this, "_pressedByKeyboard", Flag(false))?;
        if !(u.truth(u.get(this, "_isRepeating")?)) {
            sf_event = u.construct(
                u.class("scaleform.clik.events.ButtonEvent")?,
                &[
                    u.text("buttonClick"),
                    Flag(true),
                    Flag(false),
                    controller_index,
                    Number(0.0),
                    Flag(true),
                    Flag(false),
                ],
            )?;
            u.send(this, "dispatchEvent", &[sf_event])?;
        }
        u.set(this, "_isRepeating", Flag(false))?;
        Ok(Undefined)
    }

    fn handle_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "toggle")?))
            && ((!(u.truth(u.get(this, "selected")?))) || (u.truth(u.get(this, "allowDeselect")?)))
        {
            u.set(this, "selected", Flag(!(u.truth(u.get(this, "selected")?))))?;
        }
        Ok(Undefined)
    }

    fn begin_repeat(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "_repeatTimer")?,
            "delay",
            u.get(this, "repeatInterval")?,
        )?;
        u.set(u.get(this, "_repeatTimer")?, "repeatCount", Number(0.0))?;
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
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER")?,
                u.get(this, "handleRepeat")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(u.get(this, "_repeatTimer")?, "reset", &[])?;
        u.send(u.get(this, "_repeatTimer")?, "start", &[])?;
        Ok(Undefined)
    }

    fn handle_repeat(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.equals(u.get(this, "_mouseDown")?, Number(0.0)))
            && (!(u.truth(u.get(this, "_pressedByKeyboard")?)))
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
        if u.truth(u.get(this, "_autoRepeatEvent")?) {
            u.set(this, "_isRepeating", Flag(true))?;
            u.send(this, "dispatchEvent", &[u.get(this, "_autoRepeatEvent")?])?;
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

    fn get_state_prefixes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(if u.truth(u.get(this, "_selected")?) {
            u.get(this, "statesSelected")?
        } else {
            u.get(this, "statesDefault")?
        })
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        if ((!u.get(this, "constraints")?.missing())
            && (!(u.truth(u.get(this, "constraintsDisabled")?))))
            && (!u.get(this, "textField")?.missing())
        {
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("textField"), u.get(this, "textField")?],
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "repeatDelay", Number(500.0))?;
        u.set(this, "repeatInterval", Number(200.0))?;
        u.set(this, "allowDeselect", Flag(true))?;
        u.set(this, "_autoSize", u.text("none"))?;
        u.set(
            this,
            "_stateMap",
            u.record(&[
                ("up", u.list(&[u.text("up")])),
                ("over", u.list(&[u.text("over")])),
                ("down", u.list(&[u.text("down")])),
                ("release", u.list(&[u.text("release"), u.text("over")])),
                ("out", u.list(&[u.text("out"), u.text("up")])),
                ("disabled", u.list(&[u.text("disabled")])),
                ("selecting", u.list(&[u.text("selecting"), u.text("over")])),
                ("toggle", u.list(&[u.text("toggle"), u.text("up")])),
                (
                    "kb_selecting",
                    u.list(&[u.text("kb_selecting"), u.text("up")]),
                ),
                (
                    "kb_release",
                    u.list(&[u.text("kb_release"), u.text("out"), u.text("up")]),
                ),
                ("kb_down", u.list(&[u.text("kb_down"), u.text("down")])),
            ]),
        )?;
        u.set(
            this,
            "statesDefault",
            u.cast(u.list(&[u.text("")]), u.class("Vector")?),
        )?;
        u.set(
            this,
            "statesSelected",
            u.cast(
                u.list(&[u.text("selected_"), u.text("")]),
                u.class("Vector")?,
            ),
        )?;
        u.base_init(this, "scaleform.clik.controls.ToolTip", &[])?;
        u.set(this, "buttonMode", Flag(true))?;
        Ok(Undefined)
    }
}

pub mod button_bar {
    use super::*;
    pub const BUTTON_BAR: Panel = Panel {
        name: "scaleform.clik.controls.ButtonBar",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("DIRECTION_HORIZONTAL", Kind::String),
            Field("DIRECTION_VERTICAL", Kind::String),
        ],
        instance: &[
            Field("_autoSize", Kind::String),
            Field("_buttonWidth", Kind::Number),
            Field("_dataProvider", Kind::Reference),
            Field("_direction", Kind::String),
            Field("_group", Kind::Reference),
            Field("_itemRenderer", Kind::String),
            Field("_itemRendererClass", Kind::Reference),
            Field("_labelField", Kind::String),
            Field("_labelFunction", Kind::Reference),
            Field("_renderers", Kind::Reference),
            Field("_spacing", Kind::Number),
            Field("_selectedIndex", Kind::Number),
            Field("container", Kind::Reference),
            Field("_maxFit", Kind::Boolean),
            Field("_maxSize", Kind::Int),
            Field("_autoResize", Kind::Boolean),
            Method("getMaxWidth", get_max_width),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("dataProvider", get_data_provider),
            Write("dataProvider", set_data_provider),
            Write("itemRendererName", set_item_renderer_name),
            Read("spacing", get_spacing),
            Write("spacing", set_spacing),
            Read("direction", get_direction),
            Write("direction", set_direction),
            Read("autoSize", get_auto_size),
            Write("autoSize", set_auto_size),
            Read("buttonWidth", get_button_width),
            Write("buttonWidth", set_button_width),
            Read("selectedIndex", get_selected_index),
            Write("selectedIndex", set_selected_index),
            Read("selectedItem", get_selected_item),
            Read("data", get_data),
            Read("labelField", get_label_field),
            Write("labelField", set_label_field),
            Read("labelFunction", get_label_function),
            Write("labelFunction", set_label_function),
            Method("invalidateSettings", invalidate_settings),
            Method("itemToLabel", item_to_label),
            Method("getButtonAt", get_button_at),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("refreshData", refresh_data),
            Method("setMaxFit", set_max_fit),
            Method("setMaxSize", set_max_size),
            Method("updateRenderers", update_renderers),
            Write("autoResize", set_auto_resize),
            Read("autoResize", get_auto_resize),
            Method("populateData", populate_data),
            Method("populateRendererData", populate_renderer_data),
            Method("setupRenderer", setup_renderer),
            Method("handleButtonGroupChange", handle_button_group_change),
            Method("handleDataChange", handle_data_change),
            Method("changeFocus", change_focus),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_max_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut max_width = Number(0.0);
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.compare(
                u.get(u.at(u.get(this, "_renderers")?, i)?, "width")?,
                max_width,
                Comparison::Greater,
            ) {
                max_width = Number(f64::from(
                    u.int(u.get(u.at(u.get(this, "_renderers")?, i)?, "width")?),
                ));
            }
            i = Number((u.number(i)) + 1.0);
        }
        Ok(Number(f64::from(u.int(max_width))))
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        u.set(
            this,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[])?,
        )?;
        u.set(this, "_renderers", u.list(&[]))?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));

        if u.equals(u.get(this, "enabled")?, value) {
            return Ok(Undefined);
        }
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.truth(u.get(this, "_itemRendererClass")?) {
                u.set(
                    u.cast(
                        u.at(u.get(this, "_renderers")?, i)?,
                        u.get(this, "_itemRendererClass")?,
                    ),
                    "enabled",
                    value,
                )?;
            } else {
                u.set(
                    u.cast(
                        u.at(u.get(this, "_renderers")?, i)?,
                        u.class("scaleform.clik.core.UIComponent")?,
                    ),
                    "enabled",
                    value,
                )?;
            }
            i = Number((u.number(i)) + 1.0);
        }
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "focusable", value)?;
        Ok(Undefined)
    }

    fn get_data_provider(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_dataProvider")
    }

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_dataProvider")?, value) {
            return Ok(Undefined);
        }
        if !u.get(this, "_dataProvider")?.missing() {
            u.send(
                u.get(this, "_dataProvider")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "handleDataChange")?,
                    Flag(false),
                ],
            )?;
        }
        u.set(this, "_dataProvider", value)?;
        if u.get(this, "_dataProvider")?.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_dataProvider")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "handleDataChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn set_item_renderer_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let mut class_ref = Null;
        if ((u.truth(u.get(this, "_inspector")?)) && (u.equals(value, u.text("Button"))))
            || (u.equals(value, u.text("")))
        {
            return Ok(Undefined);
        }
        match (|| -> Reply<Option<Value>> {
            class_ref = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {
                return Err(Fault::Rejected);
            }
        }

        if !class_ref.missing() {
            u.set(this, "_itemRendererClass", class_ref)?;
            u.send(this, "invalidate", &[])?;
        }
        Ok(Undefined)
    }

    fn get_spacing(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_spacing")?)))
    }

    fn set_spacing(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_spacing", value)?;
        u.send(this, "invalidateSettings", &[])?;
        Ok(Undefined)
    }

    fn get_direction(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_direction")?, Kind::String))
    }

    fn set_direction(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_direction", value)?;
        u.send(this, "invalidateSettings", &[])?;
        Ok(Undefined)
    }

    fn get_auto_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_autoSize")?, Kind::String))
    }

    fn set_auto_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        if u.equals(value, u.get(this, "_autoSize")?) {
            return Ok(Undefined);
        }
        u.set(this, "_autoSize", value)?;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.set(
                u.cast(
                    u.at(u.get(this, "_renderers")?, i)?,
                    u.get(this, "_itemRendererClass")?,
                ),
                "autoSize",
                u.get(this, "_autoSize")?,
            )?;
            i = Number((u.number(i)) + 1.0);
        }
        u.send(this, "invalidateSettings", &[])?;
        Ok(Undefined)
    }

    fn get_button_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_buttonWidth")?)))
    }

    fn set_button_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_buttonWidth", value)?;
        u.send(this, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_selectedIndex")?))))
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        if u.equals(value, u.get(this, "_selectedIndex")?) {
            return Ok(Undefined);
        }
        let old_selected_index = Number(f64::from(u.int(u.get(this, "_selectedIndex")?)));
        let mut renderer = u.cast(
            u.at(u.get(this, "_renderers")?, old_selected_index)?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if u.truth(renderer) {
            u.set(renderer, "selected", Flag(false))?;
        }
        u.set(this, "_selectedIndex", value)?;
        renderer = u.cast(
            u.at(u.get(this, "_renderers")?, u.get(this, "_selectedIndex")?)?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if u.truth(renderer) {
            u.set(renderer, "selected", Flag(true))?;
        }
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.IndexEvent")?,
                &[
                    u.text("clikIndexChange"),
                    Flag(true),
                    Flag(true),
                    u.get(this, "_selectedIndex")?,
                    old_selected_index,
                    u.at(
                        u.get(this, "_dataProvider")?,
                        u.get(this, "_selectedIndex")?,
                    )?,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn get_selected_item(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_dataProvider")?,
            "requestItemAt",
            &[u.get(this, "_selectedIndex")?],
        )
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(u.get(this, "selectedItem")?, "data")
    }

    fn get_label_field(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_labelField")?, Kind::String))
    }

    fn set_label_field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_labelField", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_label_function(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_labelFunction")
    }

    fn set_label_function(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_labelFunction", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn invalidate_settings(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("settings")])?;
        Ok(Undefined)
    }

    fn item_to_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if item.missing() {
            return Ok(u.text(""));
        }
        if !u.get(this, "_labelFunction")?.missing() {
            return Ok(u.coerce(u.send(this, "_labelFunction", &[item])?, Kind::String));
        }
        if u.is(item, u.class("String")?) {
            return Ok(u.coerce(u.cast(item, u.class("String")?), Kind::String));
        }
        if (!u.get(this, "_labelField")?.missing())
            && (!u.at(item, u.get(this, "_labelField")?)?.missing())
        {
            return Ok(u.coerce(u.at(item, u.get(this, "_labelField")?)?, Kind::String));
        }
        Ok(u.coerce(u.send(item, "toString", &[])?, Kind::String))
    }

    fn get_button_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        if (u.compare(index, Number(0.0), Comparison::GreaterEqual))
            && (u.compare(
                index,
                u.path(this, &["_renderers", "length"])?,
                Comparison::Less,
            ))
        {
            return u.at(u.get(this, "_renderers")?, index);
        }
        Ok(Null)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let mut new_index = Number(f64::NAN);
        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        let renderer = u.cast(
            u.at(u.get(this, "_renderers")?, u.get(this, "_selectedIndex")?)?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if !renderer.missing() {
            u.send(renderer, "handleInput", &[event])?;
            if u.truth(u.get(event, "handled")?) {
                return Ok(Undefined);
            }
        }
        let details = u.get(event, "details")?;
        let key_press = Flag(u.truth({
            let test = Flag(u.equals(u.get(details, "value")?, u.text("keyDown")));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(details, "value")?, u.text("keyHold")))
            }
        }));
        if !(u.truth(key_press)) {
            return Ok(Undefined);
        }
        let mut index_changed = Flag(false);
        'choice1: {
            let case_value = u.get(details, "navEquivalent")?;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?
            {
                0
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?
            {
                1
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "UP")?
            {
                2
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "DOWN")?
            {
                3
            } else {
                4
            };
            if choice == 0 {
                if u.equals(
                    u.get(this, "_direction")?,
                    u.get(
                        u.class("scaleform.clik.controls.ButtonBar")?,
                        "DIRECTION_HORIZONTAL",
                    )?,
                ) {
                    new_index = Number((u.number(u.get(this, "_selectedIndex")?)) - (1.0));
                    index_changed = Flag(true);
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.equals(
                    u.get(this, "_direction")?,
                    u.get(
                        u.class("scaleform.clik.controls.ButtonBar")?,
                        "DIRECTION_HORIZONTAL",
                    )?,
                ) {
                    new_index =
                        Number(u.number(u.plus(u.get(this, "_selectedIndex")?, Number(1.0))));
                    index_changed = Flag(true);
                }
                break 'choice1;
            }
            if choice <= 2 {
                if u.equals(
                    u.get(this, "_direction")?,
                    u.get(
                        u.class("scaleform.clik.controls.ButtonBar")?,
                        "DIRECTION_VERTICAL",
                    )?,
                ) {
                    new_index = Number((u.number(u.get(this, "_selectedIndex")?)) - (1.0));
                    index_changed = Flag(true);
                }
                break 'choice1;
            }
            if choice <= 3 {
                if u.equals(
                    u.get(this, "_direction")?,
                    u.get(
                        u.class("scaleform.clik.controls.ButtonBar")?,
                        "DIRECTION_VERTICAL",
                    )?,
                ) {
                    new_index =
                        Number(u.number(u.plus(u.get(this, "_selectedIndex")?, Number(1.0))));
                    index_changed = Flag(true);
                }
                break 'choice1;
            }
            if choice <= 4 {
                break 'choice1;
            }
        }
        if u.truth(index_changed) {
            new_index = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                            new_index,
                        ],
                    )?,
                ],
            )?));
            if !u.equals(new_index, u.get(this, "_selectedIndex")?) {
                u.set(this, "selectedIndex", new_index)?;
                u.set(event, "handled", Flag(true))?;
            }
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK ButtonBar "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(this, "tabEnabled", {
            let test = u.get(this, "_focusable")?;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "enabled")?
            }
        })?;
        if u.get(this, "_group")?.missing() {
            u.set(
                this,
                "_group",
                u.construct(
                    u.class("scaleform.clik.controls.ButtonGroup")?,
                    &[u.plus(u.get(this, "name")?, u.text("Group")), this],
                )?,
            )?;
        }
        u.send(
            u.get(this, "_group")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "handleButtonGroupChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.get(this, "container")?.missing() {
            u.set(this, "container", u.construct(u.class("MovieClip")?, &[])?)?;
            u.send(this, "addChild", &[u.get(this, "container")?])?;
        }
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
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        let mut renderer: Value;
        if (((u.truth(u.send(this, "isInvalid", &[u.text("renderers")])?))
            || (u.truth(u.send(this, "isInvalid", &[u.text("data")])?)))
            || (u.truth(u.send(this, "isInvalid", &[u.text("settings")])?)))
            || (u.truth(u.send(this, "isInvalid", &[u.text("size")])?))
        {
            u.send(this, "removeChild", &[u.get(this, "container")?])?;
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            u.set(
                u.get(this, "container")?,
                "scaleX",
                Number((1.0) / (u.number(u.get(this, "scaleX")?))),
            )?;
            u.set(
                u.get(this, "container")?,
                "scaleY",
                Number((1.0) / (u.number(u.get(this, "scaleY")?))),
            )?;
            u.send(this, "addChild", &[u.get(this, "container")?])?;
            u.send(this, "updateRenderers", &[])?;
            if u.truth(u.get(this, "_autoResize")?) {
                u.set(this, "_buttonWidth", u.send(this, "getMaxWidth", &[])?)?;
                i = Number(0.0);

                while u.compare(
                    i,
                    u.path(this, &["_renderers", "length"])?,
                    Comparison::Less,
                ) {
                    u.iteration()?;
                    renderer = u.at(u.get(this, "_renderers")?, i)?;
                    u.set(
                        renderer,
                        "autoSize",
                        u.get(u.class("TextFieldAutoSize")?, "NONE")?,
                    )?;
                    u.set(renderer, "width", u.get(this, "_buttonWidth")?)?;
                    u.send(renderer, "validateNow", &[])?;
                    i = Number((u.number(i)) + 1.0);
                }
            }
        }
        Ok(Undefined)
    }

    fn refresh_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "selectedIndex",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    u.get(this, "_selectedIndex")?,
                ],
            )?,
        )?;
        if u.truth(u.get(this, "_dataProvider")?) {
            u.send(
                u.get(this, "_dataProvider")?,
                "requestItemRange",
                &[
                    Number(0.0),
                    Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    u.get(this, "populateData")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn set_max_fit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_maxFit", value)?;
        Ok(Undefined)
    }

    fn set_max_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "_maxSize", value)?;
        Ok(Undefined)
    }

    fn update_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut last_index: Value;
        let mut renderer: Value;
        let mut is_new: Value;
        let mut j: Value;
        let mut extra_renderer: Value;
        let mut next_x = Number(0.0);
        let mut next_y = Number(0.0);
        let mut overflow_index = Number(f64::from(u.int(Number(-1.0))));
        if u.is(
            u.at(u.get(this, "_renderers")?, Number(0.0))?,
            u.get(this, "_itemRendererClass")?,
        ) {
            while u.compare(
                u.path(this, &["_renderers", "length"])?,
                u.path(this, &["_dataProvider", "length"])?,
                Comparison::Greater,
            ) {
                u.iteration()?;
                last_index = Number(f64::from(u.int(Number(
                    (u.number(u.path(this, &["_renderers", "length"])?)) - (1.0),
                ))));
                if u.truth(u.send(
                    u.get(this, "container")?,
                    "contains",
                    &[u.at(u.get(this, "_renderers")?, last_index)?],
                )?) {
                    u.send(
                        u.get(this, "container")?,
                        "removeChild",
                        &[u.at(u.get(this, "_renderers")?, last_index)?],
                    )?;
                }
                u.send(
                    u.get(this, "_renderers")?,
                    "splice",
                    &[
                        {
                            let prior = last_index;
                            _ = Number(f64::from(u.int(Number((u.number(prior)) - 1.0))));
                            prior
                        },
                        Number(1.0),
                    ],
                )?;
            }
        } else {
            while u.compare(
                u.path(this, &["container", "numChildren"])?,
                Number(0.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                u.send(u.get(this, "container")?, "removeChildAt", &[Number(0.0)])?;
            }
            u.set(u.get(this, "_renderers")?, "length", Number(0.0))?;
        }
        let mut i = Number(0.0);

        while (u.compare(
            i,
            u.path(this, &["_dataProvider", "length"])?,
            Comparison::Less,
        )) && (u.equals(overflow_index, Number(-1.0)))
        {
            u.iteration()?;
            is_new = Flag(false);
            if u.compare(
                i,
                u.path(this, &["_renderers", "length"])?,
                Comparison::Less,
            ) {
                renderer = u.at(u.get(this, "_renderers")?, i)?;
            } else {
                renderer = u.construct(u.get(this, "_itemRendererClass")?, &[])?;
                u.send(this, "setupRenderer", &[renderer, i])?;
                is_new = Flag(true);
            }
            u.send(this, "populateRendererData", &[renderer, i])?;
            if (u.equals(
                u.get(this, "_autoSize")?,
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            )) && (u.compare(
                u.get(this, "_buttonWidth")?,
                Number(0.0),
                Comparison::Greater,
            )) {
                u.set(renderer, "width", u.get(this, "_buttonWidth")?)?;
            } else if !u.equals(
                u.get(this, "_autoSize")?,
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            ) {
                u.set(renderer, "autoSize", u.get(this, "_autoSize")?)?;
            }
            u.send(renderer, "validateNow", &[])?;
            if u.equals(
                u.get(this, "_direction")?,
                u.get(
                    u.class("scaleform.clik.controls.ButtonBar")?,
                    "DIRECTION_HORIZONTAL",
                )?,
            ) {
                if (u.compare(
                    u.get(this, "_width")?,
                    u.add(&[u.get(renderer, "width")?, u.get(this, "_spacing")?, next_x]),
                    Comparison::Greater,
                )) || (u.truth(u.get(this, "_maxFit")?))
                {
                    u.set(renderer, "y", Number(0.0))?;
                    u.set(renderer, "x", next_x)?;
                    next_x = Number(u.number(u.plus(
                        next_x,
                        u.plus(u.get(renderer, "width")?, u.get(this, "_spacing")?),
                    )));
                } else {
                    overflow_index = Number(f64::from(u.int(i)));
                    renderer = Null;
                }
            } else if u.compare(
                u.get(this, "_height")?,
                u.add(&[u.get(renderer, "height")?, u.get(this, "_spacing")?, next_y]),
                Comparison::Greater,
            ) {
                u.set(renderer, "x", Number(0.0))?;
                u.set(renderer, "y", next_y)?;
                next_y = Number(u.number(u.plus(
                    next_y,
                    u.plus(u.get(renderer, "height")?, u.get(this, "_spacing")?),
                )));
            } else {
                overflow_index = Number(f64::from(u.int(i)));
                renderer = Null;
            }
            if (u.truth(is_new)) && (!renderer.missing()) {
                u.set(renderer, "group", u.get(this, "_group")?)?;
                u.send(u.get(this, "container")?, "addChild", &[renderer])?;
                u.send(u.get(this, "_renderers")?, "push", &[renderer])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if u.compare(overflow_index, Number(-1.0), Comparison::Greater) {
            j = Number(f64::from(u.int(Number(
                (u.number(u.path(this, &["_renderers", "length"])?)) - (1.0),
            ))));

            while u.compare(j, overflow_index, Comparison::GreaterEqual) {
                u.iteration()?;
                extra_renderer = u.at(u.get(this, "_renderers")?, j)?;
                if u.truth(extra_renderer) {
                    if u.truth(u.send(u.get(this, "container")?, "contains", &[extra_renderer])?) {
                        u.send(u.get(this, "container")?, "removeChild", &[extra_renderer])?;
                    }
                    u.send(u.get(this, "_renderers")?, "splice", &[j, Number(1.0)])?;
                }
                j = Number(f64::from(u.int(Number((u.number(j)) - 1.0))));
            }
        }
        u.set(
            this,
            "selectedIndex",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    u.get(this, "_selectedIndex")?,
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn set_auto_resize(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_autoResize", value)?;
        Ok(Undefined)
    }

    fn get_auto_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_autoResize")?)))
    }

    fn populate_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            renderer = u.cast(
                u.at(u.get(this, "_renderers")?, i)?,
                u.class("scaleform.clik.controls.Button")?,
            );
            u.send(this, "populateRendererData", &[renderer, i])?;
            u.send(renderer, "validateNow", &[])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn populate_renderer_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);
        let index = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.set(
            renderer,
            "label",
            u.send(
                this,
                "itemToLabel",
                &[u.send(u.get(this, "_dataProvider")?, "requestItemAt", &[index])?],
            )?,
        )?;
        u.set(
            renderer,
            "data",
            u.send(u.get(this, "_dataProvider")?, "requestItemAt", &[index])?,
        )?;
        u.set(
            renderer,
            "selected",
            Flag(u.equals(index, u.get(this, "selectedIndex")?)),
        )?;
        Ok(Undefined)
    }

    fn setup_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);
        u.set(renderer, "owner", this)?;
        u.set(renderer, "focusable", Flag(false))?;
        u.set(renderer, "focusTarget", this)?;
        u.set(renderer, "toggle", Flag(true))?;
        u.set(renderer, "allowDeselect", Flag(false))?;
        Ok(Undefined)
    }

    fn handle_button_group_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        _ = u.cast(event, u.class("scaleform.clik.events.ButtonEvent")?);
        if !u.equals(
            u.path(this, &["_group", "selectedIndex"])?,
            u.get(this, "selectedIndex")?,
        ) {
            u.set(
                this,
                "selectedIndex",
                u.path(this, &["_group", "selectedIndex"])?,
            )?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ButtonBarEvent")?,
                    &[
                        u.text("buttonSelect"),
                        Flag(false),
                        Flag(true),
                        u.get(this, "_selectedIndex")?,
                        u.cast(
                            u.get(event, "target")?,
                            u.class("scaleform.clik.controls.Button")?,
                        ),
                    ],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_data_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer = u.cast(
            u.at(u.get(this, "_renderers")?, u.get(this, "_selectedIndex")?)?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if renderer.missing() {
            return Ok(Undefined);
        }
        u.set(
            renderer,
            "displayFocus",
            Flag(u.compare(u.get(this, "_focused")?, Number(0.0), Comparison::Greater)),
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DIRECTION_HORIZONTAL", u.text("horizontal"))?;
        u.set(this, "DIRECTION_VERTICAL", u.text("vertical"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_autoSize", u.text("none"))?;
        u.set(this, "_buttonWidth", Number(0.0))?;
        u.set(this, "_direction", u.text("horizontal"))?;
        u.set(this, "_itemRenderer", u.text("Button"))?;
        u.set(this, "_labelField", u.text("label"))?;
        u.set(this, "_spacing", Number(0.0))?;
        u.set(this, "_selectedIndex", Number(-1.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod button_group {
    use super::*;
    pub const BUTTON_GROUP: Panel = Panel {
        name: "scaleform.clik.controls.ButtonGroup",
        base: "EventDispatcher",
        interfaces: &[],
        shared: &[
            Field("groups", Kind::Reference),
            Method("getGroup", get_group),
        ],
        instance: &[
            Field("multiselect", Kind::Boolean),
            Field("name", Kind::String),
            Field("weakScope", Kind::Reference),
            Field("selectedButton", Kind::Reference),
            Field("_children", Kind::Reference),
            Read("length", get_length),
            Read("data", get_data),
            Read("selectedIndex", get_selected_index),
            Read("scope", get_scope),
            Method("addButton", add_button),
            Method("removeButton", remove_button),
            Method("getButtonAt", get_button_at),
            Method("setSelectedButtonByIndex", set_selected_button_by_index),
            Method("hasButton", has_button),
            Method("toString", to_string),
            Method("handleSelect", handle_select),
            Method("updateSelectedButton", update_selected_button),
            Method("handleClick", handle_click),
            Method("handleRemoved", handle_removed),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_group(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let scope_ = Value::arg(args, 1);

        let mut list = u.at(u.get(this, "groups")?, scope_)?;
        if list.missing() {
            list = u.put(
                u.get(this, "groups")?,
                scope_,
                u.construct(u.class("Object")?, &[])?,
            )?;
        }
        let mut group = u.at(list, u.send(name, "toLowerCase", &[])?)?;
        if group.missing() {
            group = u.put(
                list,
                u.send(name, "toLowerCase", &[])?,
                u.construct(
                    u.class("scaleform.clik.controls.ButtonGroup")?,
                    &[name, scope_],
                )?,
            )?;
        }
        Ok(group)
    }

    fn get_length(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_children", "length"])?) as u32,
        )))
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(u.get(this, "selectedButton")?, "data")
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.send(
            u.get(this, "_children")?,
            "indexOf",
            &[u.get(this, "selectedButton")?],
        )?))))
    }

    fn get_scope(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let a: Value;
        let mut doc = Null;
        {
            let iteration_values = u.get(this, "scope")?;
            if let Some(key_of) = u.keys(iteration_values)?.into_iter().next() {
                u.iteration()?;
                a = u.coerce(key_of, Kind::String);
                doc = u.cast(a, u.class("DisplayObjectContainer")?);
            }
        }
        Ok(doc)
    }

    fn add_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        u.send(this, "removeButton", &[button])?;
        u.send(u.get(this, "_children")?, "push", &[button])?;
        if u.truth(u.get(button, "selected")?) {
            u.send(this, "updateSelectedButton", &[button, Flag(true)])?;
        }
        u.send(
            button,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "SELECT")?,
                u.get(this, "handleSelect")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            button,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "handleClick")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            button,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED")?,
                u.get(this, "handleRemoved")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn remove_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);

        let index = Number(f64::from(u.int(u.send(
            u.get(this, "_children")?,
            "indexOf",
            &[button],
        )?)));
        if u.equals(index, Number(-1.0)) {
            return Ok(Undefined);
        }
        u.send(u.get(this, "_children")?, "splice", &[index, Number(1.0)])?;
        u.send(
            button,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "SELECT")?,
                u.get(this, "handleSelect")?,
                Flag(false),
            ],
        )?;
        u.send(
            button,
            "removeEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "handleClick")?,
                Flag(false),
            ],
        )?;
        Ok(Undefined)
    }

    fn get_button_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.cast(
            u.at(u.get(this, "_children")?, index)?,
            u.class("scaleform.clik.controls.Button")?,
        ))
    }

    fn set_selected_button_by_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let selected = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        let mut success = Flag(false);

        let btn = u.cast(
            u.at(u.get(this, "_children")?, index)?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if !btn.missing() {
            u.set(btn, "selected", selected)?;
            success = Flag(true);
        }
        Ok(Flag(u.truth(success)))
    }

    fn has_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        Ok(Flag(u.compare(
            u.send(u.get(this, "_children")?, "indexOf", &[button])?,
            Number(-1.0),
            Comparison::Greater,
        )))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK ButtonGroup "),
                u.get(this, "name")?,
                u.text(" ("),
                u.path(this, &["_children", "length"])?,
                u.text(")]"),
            ]),
            Kind::String,
        ))
    }

    fn handle_select(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let button = u.cast(
            u.get(event, "target")?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if u.truth(u.get(button, "selected")?) {
            u.send(this, "updateSelectedButton", &[button, Flag(true)])?;
        } else {
            u.send(this, "updateSelectedButton", &[button, Flag(false)])?;
        }
        Ok(Undefined)
    }

    fn update_selected_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        let selected = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));

        if (u.truth(selected)) && (u.equals(button, u.get(this, "selectedButton")?)) {
            return Ok(Undefined);
        }
        let turn_off_only = Flag(u.truth({
            let test = {
                let test = {
                    let test = Flag(!(u.truth(selected)));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(button, u.get(this, "selectedButton")?))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    u.get(button, "allowDeselect")?
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(this, "multiselect")?)))
            }
        }));
        let old_button = u.get(this, "selectedButton")?;
        if u.truth(selected) {
            u.set(this, "selectedButton", button)?;
        }
        if ((u.truth(selected)) && (!old_button.missing()))
            && (!(u.truth(u.get(this, "multiselect")?)))
        {
            u.set(old_button, "selected", Flag(false))?;
        }
        if u.truth(turn_off_only) {
            u.set(this, "selectedButton", Null)?;
        } else if !(u.truth(selected)) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn handle_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let button: Value;
        if u.truth(u.get(this, "multiselect")?) {
            button = u.cast(
                u.get(event, "target")?,
                u.class("scaleform.clik.controls.Button")?,
            );
            u.send(this, "updateSelectedButton", &[button, Flag(true)])?;
        }
        u.send(this, "dispatchEvent", &[event])?;
        Ok(Undefined)
    }

    fn handle_removed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            this,
            "removeButton",
            &[u.cast(
                u.get(event, "target")?,
                u.class("scaleform.clik.controls.Button")?,
            )],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "groups",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let group_name = u.coerce(Value::arg(args, 0), Kind::String);
        let scope_ = Value::arg(args, 1);
        u.base_init(this, "EventDispatcher", &[])?;
        u.set(this, "name", group_name)?;
        u.set(
            this,
            "weakScope",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.put(u.get(this, "weakScope")?, scope_, Null)?;
        u.set(this, "_children", u.list(&[]))?;
        Ok(Undefined)
    }
}

pub mod button_group_hud {
    use super::*;
    pub const BUTTON_GROUP_HUD: Panel = Panel {
        name: "scaleform.clik.controls.ButtonGroup",
        base: "EventDispatcher",
        interfaces: &[],
        shared: &[
            Field("groups", Kind::Reference),
            Method("getGroup", get_group),
        ],
        instance: &[
            Field("multiselect", Kind::Boolean),
            Field("name", Kind::String),
            Field("weakScope", Kind::Reference),
            Field("selectedButton", Kind::Reference),
            Field("_children", Kind::Reference),
            Read("length", get_length),
            Read("data", get_data),
            Read("selectedIndex", get_selected_index),
            Read("scope", get_scope),
            Method("addButton", add_button),
            Method("removeButton", remove_button),
            Method("getButtonAt", get_button_at),
            Method("setSelectedButtonByIndex", set_selected_button_by_index),
            Method("hasButton", has_button),
            Method("toString", to_string),
            Method("handleSelect", handle_select),
            Method("updateSelectedButton", update_selected_button),
            Method("handleClick", handle_click),
            Method("handleRemoved", handle_removed),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_group(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let scope_ = Value::arg(args, 1);

        let mut list = u.at(u.get(this, "groups")?, scope_)?;
        if list.missing() {
            list = u.put(
                u.get(this, "groups")?,
                scope_,
                u.construct(u.class("Object")?, &[])?,
            )?;
        }
        let mut group = u.at(list, u.send(name, "toLowerCase", &[])?)?;
        if group.missing() {
            group = u.put(
                list,
                u.send(name, "toLowerCase", &[])?,
                u.construct(
                    u.class("scaleform.clik.controls.ButtonGroup")?,
                    &[name, scope_],
                )?,
            )?;
        }
        Ok(group)
    }

    fn get_length(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_children", "length"])?) as u32,
        )))
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(u.get(this, "selectedButton")?, "data")
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.send(
            u.get(this, "_children")?,
            "indexOf",
            &[u.get(this, "selectedButton")?],
        )?))))
    }

    fn get_scope(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let a: Value;
        let mut doc = Null;
        {
            let iteration_values = u.get(this, "scope")?;
            if let Some(key_of) = u.keys(iteration_values)?.into_iter().next() {
                u.iteration()?;
                a = u.coerce(key_of, Kind::String);
                doc = u.cast(a, u.class("DisplayObjectContainer")?);
            }
        }
        Ok(doc)
    }

    fn add_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        u.send(this, "removeButton", &[button])?;
        u.send(u.get(this, "_children")?, "push", &[button])?;
        if u.truth(u.get(button, "selected")?) {
            u.send(this, "updateSelectedButton", &[button, Flag(true)])?;
        }
        u.send(
            button,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "SELECT")?,
                u.get(this, "handleSelect")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            button,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "handleClick")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            button,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED")?,
                u.get(this, "handleRemoved")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn remove_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);

        let index = Number(f64::from(u.int(u.send(
            u.get(this, "_children")?,
            "indexOf",
            &[button],
        )?)));
        if u.equals(index, Number(-1.0)) {
            return Ok(Undefined);
        }
        u.send(u.get(this, "_children")?, "splice", &[index, Number(1.0)])?;
        u.send(
            button,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "SELECT")?,
                u.get(this, "handleSelect")?,
                Flag(false),
            ],
        )?;
        u.send(
            button,
            "removeEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "handleClick")?,
                Flag(false),
            ],
        )?;
        Ok(Undefined)
    }

    fn get_button_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.cast(
            u.at(u.get(this, "_children")?, index)?,
            u.class("scaleform.clik.controls.Button")?,
        ))
    }

    fn set_selected_button_by_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let selected = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));

        let mut success = Flag(false);
        let btn = u.cast(
            u.at(u.get(this, "_children")?, index)?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if !btn.missing() {
            u.set(btn, "selected", selected)?;
            success = Flag(true);
        }
        Ok(Flag(u.truth(success)))
    }

    fn has_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        Ok(Flag(u.compare(
            u.send(u.get(this, "_children")?, "indexOf", &[button])?,
            Number(-1.0),
            Comparison::Greater,
        )))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK ButtonGroup "),
                u.get(this, "name")?,
                u.text(" ("),
                u.path(this, &["_children", "length"])?,
                u.text(")]"),
            ]),
            Kind::String,
        ))
    }

    fn handle_select(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let button = u.cast(
            u.get(event, "target")?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if u.truth(u.get(button, "selected")?) {
            u.send(this, "updateSelectedButton", &[button, Flag(true)])?;
        } else {
            u.send(this, "updateSelectedButton", &[button, Flag(false)])?;
        }
        Ok(Undefined)
    }

    fn update_selected_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        let selected = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));

        if (u.truth(selected)) && (u.equals(button, u.get(this, "selectedButton")?)) {
            return Ok(Undefined);
        }
        let turn_off_only = Flag(u.truth({
            let test = {
                let test = {
                    let test = Flag(!(u.truth(selected)));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(button, u.get(this, "selectedButton")?))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    u.get(button, "allowDeselect")?
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(this, "multiselect")?)))
            }
        }));
        let old_button = u.get(this, "selectedButton")?;
        if u.truth(selected) {
            u.set(this, "selectedButton", button)?;
        }
        if ((u.truth(selected)) && (!old_button.missing()))
            && (!(u.truth(u.get(this, "multiselect")?)))
        {
            u.set(old_button, "selected", Flag(false))?;
        }
        if u.truth(turn_off_only) {
            u.set(this, "selectedButton", Null)?;
        } else if !(u.truth(selected)) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn handle_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let button: Value;
        if u.truth(u.get(this, "multiselect")?) {
            button = u.cast(
                u.get(event, "target")?,
                u.class("scaleform.clik.controls.Button")?,
            );
            u.send(this, "updateSelectedButton", &[button, Flag(true)])?;
        }
        u.send(this, "dispatchEvent", &[event])?;
        Ok(Undefined)
    }

    fn handle_removed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            this,
            "removeButton",
            &[u.cast(
                u.get(event, "target")?,
                u.class("scaleform.clik.controls.Button")?,
            )],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "groups",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let group_name = u.coerce(Value::arg(args, 0), Kind::String);
        let scope_ = Value::arg(args, 1);
        u.base_init(this, "EventDispatcher", &[])?;
        u.set(this, "name", group_name)?;
        u.set(
            this,
            "weakScope",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.put(u.get(this, "weakScope")?, scope_, Null)?;
        u.set(this, "_children", u.list(&[]))?;
        Ok(Undefined)
    }
}

pub mod check_box {
    use super::*;
    pub const CHECK_BOX: Panel = Panel {
        name: "scaleform.clik.controls.CheckBox",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("initialize", initialize),
            Method("handleMouseRollOver", handle_mouse_roll_over),
            Method("handleMouseRelease", handle_mouse_release),
            Read("autoRepeat", get_auto_repeat),
            Write("autoRepeat", set_auto_repeat),
            Read("toggle", get_toggle),
            Write("toggle", set_toggle),
            Method("toString", to_string),
        ],
        start: None,
        create: None,
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "initialize", &[])?;
        u.set(this, "_toggle", Flag(true))?;
        Ok(Undefined)
    }

    fn handle_mouse_roll_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.base_send(
            this,
            "scaleform.clik.controls.Button",
            "handleMouseRollOver",
            &[event],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(1.0)],
        )?;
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

    fn get_auto_repeat(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn set_auto_repeat(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_toggle(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(true))
    }

    fn set_toggle(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK CheckBox "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }
}

pub mod core_list {
    use super::*;
    pub const CORE_LIST: Panel = Panel {
        name: "scaleform.clik.controls.CoreList",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("isScroll", Kind::Boolean),
            Field("_selectedIndex", Kind::Int),
            Field("_newSelectedIndex", Kind::Int),
            Field("_dataProvider", Kind::Reference),
            Field("_labelField", Kind::String),
            Field("_labelFunction", Kind::Reference),
            Field("_itemRenderer", Kind::Reference),
            Field("_itemRendererName", Kind::String),
            Field("_renderers", Kind::Reference),
            Field("_usingExternalRenderers", Kind::Boolean),
            Field("_totalRenderers", Kind::Uint),
            Field("_state", Kind::String),
            Field("_newFrame", Kind::String),
            Field("container", Kind::Reference),
            Method("initialize", initialize),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("itemRendererName", get_item_renderer_name),
            Write("itemRendererName", set_item_renderer_name),
            Read("itemRenderer", get_item_renderer),
            Write("itemRenderer", set_item_renderer),
            Write("itemRendererInstanceName", set_item_renderer_instance_name),
            Write("itemRendererList", set_item_renderer_list),
            Read("selectedIndex", get_selected_index),
            Write("selectedIndex", set_selected_index),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("dataProvider", get_data_provider),
            Write("dataProvider", set_data_provider),
            Read("labelField", get_label_field),
            Write("labelField", set_label_field),
            Read("labelFunction", get_label_function),
            Write("labelFunction", set_label_function),
            Read("availableWidth", get_available_width),
            Read("availableHeight", get_available_height),
            Method("scrollToIndex", scroll_to_index),
            Method("scrollToSelected", scroll_to_selected),
            Method("itemToLabel", item_to_label),
            Method("getRendererAt", get_renderer_at),
            Method("invalidateRenderers", invalidate_renderers),
            Method("invalidateSelectedIndex", invalidate_selected_index),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("refreshData", refresh_data),
            Method("updateSelectedIndex", update_selected_index),
            Method("calculateRendererTotal", calculate_renderer_total),
            Method("drawLayout", draw_layout),
            Method("drawRenderers", draw_renderers),
            Method("createRenderer", create_renderer),
            Method("setupRenderer", setup_renderer),
            Method("cleanUpRenderer", clean_up_renderer),
            Method("dispatchItemEvent", dispatch_item_event),
            Method("handleDataChange", handle_data_change),
            Method("handleItemClick", handle_item_click),
            Method("handleMouseWheel", handle_mouse_wheel),
            Method("scrollList", scroll_list),
            Method("setState", set_state),
        ],
        start: None,
        create: Some(build),
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[])?,
        )?;
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "focusable", value)?;
        Ok(Undefined)
    }

    fn get_item_renderer_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_itemRendererName")?, Kind::String))
    }

    fn set_item_renderer_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        if ((u.truth(u.get(this, "_inspector")?)) && (u.equals(value, u.text(""))))
            || (u.equals(value, u.text("")))
        {
            return Ok(Undefined);
        }
        let class_ref = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
        if !class_ref.missing() {
            u.set(this, "itemRenderer", class_ref)?;
        }
        Ok(Undefined)
    }

    fn get_item_renderer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_itemRenderer")
    }

    fn set_item_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_itemRenderer", value)?;
        u.send(this, "invalidateRenderers", &[])?;
        Ok(Undefined)
    }

    fn set_item_renderer_instance_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        let mut clip: Value;
        if ((value.missing()) || (u.equals(value, u.text(""))))
            || (u.get(this, "parent")?.missing())
        {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);
        let mut new_renderers = u.construct(u.class("Vector")?, &[])?;

        while u.truth({
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            i
        }) {
            u.iteration()?;
            clip = u.cast(
                u.send(
                    u.get(this, "parent")?,
                    "getChildByName",
                    &[u.plus(value, i)],
                )?,
                u.class("scaleform.clik.interfaces.IListItemRenderer")?,
            );
            if clip.missing() {
                if u.equals(i, Number(0.0)) {
                    continue;
                }
                break;
            }
            u.send(new_renderers, "push", &[clip])?;
        }
        if u.equals(u.get(new_renderers, "length")?, Number(0.0)) {
            if u.truth(u.get(this, "componentInspectorSetting")?) {
                return Ok(Undefined);
            }
            new_renderers = Null;
        }
        u.set(this, "itemRendererList", new_renderers)?;
        Ok(Undefined)
    }

    fn set_item_renderer_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let mut l: Value;
        let mut i: Value;
        if u.truth(u.get(this, "_usingExternalRenderers")?) {
            l = Number(f64::from(
                u.int(u.path(this, &["_renderers", "length"])?) as u32
            ));
            i = Number(0.0);

            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                u.send(
                    this,
                    "cleanUpRenderer",
                    &[u.send(this, "getRendererAt", &[i])?],
                )?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        u.set(this, "_usingExternalRenderers", Flag(!value.missing()))?;
        u.set(this, "_renderers", value)?;
        if u.truth(u.get(this, "_usingExternalRenderers")?) {
            l = Number(f64::from(
                u.int(u.path(this, &["_renderers", "length"])?) as u32
            ));
            i = Number(0.0);

            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                u.send(
                    this,
                    "setupRenderer",
                    &[u.send(this, "getRendererAt", &[i])?],
                )?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
            u.set(
                this,
                "_totalRenderers",
                u.path(this, &["_renderers", "length"])?,
            )?;
        }
        u.send(this, "invalidateRenderers", &[])?;
        Ok(Undefined)
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_selectedIndex")?))))
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.equals(u.get(this, "_selectedIndex")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_selectedIndex", value)?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ListEvent")?,
                &[
                    u.text("listIndexChange"),
                    Flag(true),
                    Flag(false),
                    u.get(this, "_selectedIndex")?,
                    Number(-1.0),
                    Number(-1.0),
                    u.send(this, "getRendererAt", &[u.get(this, "_selectedIndex")?])?,
                    u.at(u.get(this, "dataProvider")?, u.get(this, "_selectedIndex")?)?,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        let l: Value;
        let mut i: Value;
        let mut renderer: Value;
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.send(
            this,
            "setState",
            &[
                if u.truth(u.base_get(this, "scaleform.clik.core.UIComponent", "enabled")?) {
                    u.text("default")
                } else {
                    u.text("disabled")
                },
            ],
        )?;
        if !u.get(this, "_renderers")?.missing() {
            l = Number(f64::from(
                u.int(u.path(this, &["_renderers", "length"])?) as u32
            ));
            i = Number(0.0);

            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                renderer = u.send(this, "getRendererAt", &[i])?;
                u.set(renderer, "enabled", u.get(this, "enabled")?)?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        Ok(Undefined)
    }

    fn get_data_provider(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_dataProvider")
    }

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_dataProvider")?, value) {
            return Ok(Undefined);
        }
        if !u.get(this, "_dataProvider")?.missing() {
            u.send(
                u.get(this, "_dataProvider")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "handleDataChange")?,
                    Flag(false),
                ],
            )?;
        }
        u.set(this, "_dataProvider", value)?;
        if u.get(this, "_dataProvider")?.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_dataProvider")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "handleDataChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_label_field(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_labelField")?, Kind::String))
    }

    fn set_label_field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_labelField", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_label_function(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_labelFunction")
    }

    fn set_label_function(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_labelFunction", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_available_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_width")?)))
    }

    fn get_available_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_height")?)))
    }

    fn scroll_to_index(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn scroll_to_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "scrollToIndex", &[u.get(this, "_selectedIndex")?])?;
        Ok(Undefined)
    }

    fn item_to_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if item.missing() {
            return Ok(u.text(""));
        }
        if !u.get(this, "_labelFunction")?.missing() {
            return Ok(u.coerce(u.send(this, "_labelFunction", &[item])?, Kind::String));
        }
        if ((!u.get(this, "_labelField")?.missing()) && (u.has(u.get(this, "_labelField")?, item)))
            && (!u.at(item, u.get(this, "_labelField")?)?.missing())
        {
            return Ok(u.coerce(u.at(item, u.get(this, "_labelField")?)?, Kind::String));
        }
        Ok(u.coerce(u.send(item, "toString", &[])?, Kind::String))
    }

    fn get_renderer_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let offset = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))),
        ));

        if u.get(this, "_renderers")?.missing() {
            return Ok(Null);
        }
        let new_index = Number(f64::from(
            u.int(Number((u.number(index)) - (u.number(offset)))) as u32,
        ));
        if u.compare(
            new_index,
            u.path(this, &["_renderers", "length"])?,
            Comparison::GreaterEqual,
        ) {
            return Ok(Null);
        }
        Ok(u.cast(
            u.at(u.get(this, "_renderers")?, new_index)?,
            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
        ))
    }

    fn invalidate_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("renderers")])?;
        Ok(Undefined)
    }

    fn invalidate_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("selectedIndex")])?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK CoreList "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        if u.get(this, "container")?.missing() {
            u.set(this, "container", u.construct(u.class("Sprite")?, &[])?)?;
            u.send(this, "addChild", &[u.get(this, "container")?])?;
        }
        u.set(this, "tabEnabled", {
            let test = u.get(this, "_focusable")?;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "enabled")?
            }
        })?;
        u.set(this, "tabChildren", Flag(false))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                u.get(this, "handleMouseWheel")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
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
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        let l: Value;
        let mut renderer: Value;
        let mut display_object: Value;
        if u.truth(u.send(this, "isInvalid", &[u.text("selectedIndex")])?) {
            u.send(this, "updateSelectedIndex", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?)
            && u.truth(u.get(this, "_newFrame")?)
        {
            u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
            u.set(this, "_newFrame", Null)?;
        }
        if (!(u.truth(u.get(this, "_usingExternalRenderers")?)))
            && (u.truth(u.send(this, "isInvalid", &[u.text("renderers")])?))
        {
            if !u.get(this, "_renderers")?.missing() {
                l = Number(f64::from(
                    u.int(u.path(this, &["_renderers", "length"])?) as u32
                ));
                i = Number(0.0);

                while u.compare(i, l, Comparison::Less) {
                    u.iteration()?;
                    renderer = u.send(this, "getRendererAt", &[i])?;
                    u.send(this, "cleanUpRenderer", &[renderer])?;
                    display_object = u.cast(renderer, u.class("DisplayObject")?);
                    if u.truth(u.send(u.get(this, "container")?, "contains", &[display_object])?) {
                        u.send(u.get(this, "container")?, "removeChild", &[display_object])?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
            }
            u.set(this, "_renderers", u.construct(u.class("Vector")?, &[])?)?;
            u.send(this, "invalidateData", &[])?;
        }
        if (!(u.truth(u.get(this, "_usingExternalRenderers")?)))
            && (u.truth(u.send(this, "isInvalid", &[u.text("size")])?))
        {
            u.send(this, "removeChild", &[u.get(this, "container")?])?;
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            u.set(
                u.get(this, "container")?,
                "scaleX",
                Number((1.0) / (u.number(u.get(this, "scaleX")?))),
            )?;
            u.set(
                u.get(this, "container")?,
                "scaleY",
                Number((1.0) / (u.number(u.get(this, "scaleY")?))),
            )?;
            u.set(
                this,
                "_totalRenderers",
                u.send(
                    this,
                    "calculateRendererTotal",
                    &[
                        u.get(this, "availableWidth")?,
                        u.get(this, "availableHeight")?,
                    ],
                )?,
            )?;
            u.send(this, "addChild", &[u.get(this, "container")?])?;
            u.send(this, "invalidateData", &[])?;
        }
        if (!(u.truth(u.get(this, "_usingExternalRenderers")?)))
            && (u.truth(u.send(this, "isInvalid", &[u.text("renderers"), u.text("size")])?))
        {
            u.send(this, "drawRenderers", &[u.get(this, "_totalRenderers")?])?;
            u.send(this, "drawLayout", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "refreshData", &[])?;
        }
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
            u.send(this, "setState", &[u.text("focused"), u.text("default")])?;
        } else {
            u.send(this, "setState", &[u.text("default")])?;
        }
        Ok(Undefined)
    }

    fn refresh_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn update_selected_index(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn calculate_renderer_total(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let height = Number(u.number(Value::arg(args, 1)));
        Ok(Number(f64::from(u.int(Number(f64::from(
            (u.int(Number((u.number(height)) / (20.0)))).wrapping_shr(0_i32 as u32),
        ))) as u32)))
    }

    fn draw_layout(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn draw_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut display_object: Value;
        if u.get(this, "_itemRenderer")?.missing() {
            return Ok(Undefined);
        }
        let mut i = Number(f64::from(u.int(u.path(this, &["_renderers", "length"])?)));

        while u.compare(i, u.get(this, "_totalRenderers")?, Comparison::Less) {
            u.iteration()?;
            renderer = u.send(this, "createRenderer", &[i])?;
            if renderer.missing() {
                break;
            }
            u.send(u.get(this, "_renderers")?, "push", &[renderer])?;
            u.send(
                u.get(this, "container")?,
                "addChild",
                &[u.cast(renderer, u.class("DisplayObject")?)],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let l = Number(f64::from(u.int(u.path(this, &["_renderers", "length"])?)));
        i = Number(f64::from(u.int(Number((u.number(l)) - (1.0)))));

        while u.compare(i, u.get(this, "_totalRenderers")?, Comparison::GreaterEqual) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            if !renderer.missing() {
                u.send(this, "cleanUpRenderer", &[renderer])?;
                display_object = u.cast(renderer, u.class("DisplayObject")?);
                if u.truth(u.send(u.get(this, "container")?, "contains", &[display_object])?) {
                    u.send(u.get(this, "container")?, "removeChild", &[display_object])?;
                }
            }
            u.send(u.get(this, "_renderers")?, "splice", &[i, Number(1.0)])?;
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        Ok(Undefined)
    }

    fn create_renderer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer = u.cast(
            u.construct(u.get(this, "_itemRenderer")?, &[])?,
            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
        );
        if renderer.missing() {
            return Ok(Null);
        }
        u.send(this, "setupRenderer", &[renderer])?;
        Ok(renderer)
    }

    fn setup_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);
        u.set(renderer, "owner", this)?;
        u.set(renderer, "focusTarget", this)?;
        u.set(renderer, "tabEnabled", Flag(false))?;
        u.set(renderer, "doubleClickEnabled", Flag(true))?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.text("buttonPress"),
                u.get(this, "dispatchItemEvent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "handleItemClick")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "dispatchItemEvent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "dispatchItemEvent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            renderer,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "dispatchItemEvent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.truth(u.get(this, "_usingExternalRenderers")?) {
            u.send(
                renderer,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                    u.get(this, "handleMouseWheel")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn clean_up_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let renderer = Value::arg(args, 0);
        u.set(renderer, "owner", Null)?;
        u.set(renderer, "focusTarget", Null)?;
        u.set(renderer, "doubleClickEnabled", Flag(false))?;
        u.send(
            renderer,
            "removeEventListener",
            &[u.text("buttonPress"), u.get(this, "dispatchItemEvent")?],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[u.text("buttonClick"), u.get(this, "handleItemClick")?],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "dispatchItemEvent")?,
            ],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "dispatchItemEvent")?,
            ],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "dispatchItemEvent")?,
            ],
        )?;
        u.send(
            renderer,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                u.get(this, "handleMouseWheel")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn dispatch_item_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let mut type_ = Null;

        'choice1: {
            let case_value = u.get(event, "type")?;
            let choice = if case_value == u.text("buttonPress") {
                0
            } else if case_value == u.text("buttonClick") {
                1
            } else if case_value == u.get(u.class("MouseEvent")?, "ROLL_OVER")? {
                2
            } else if case_value == u.get(u.class("MouseEvent")?, "ROLL_OUT")? {
                3
            } else if case_value == u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")? {
                4
            } else {
                5
            };
            if choice == 0 {
                type_ = u.text("itemPress");
                break 'choice1;
            }
            if choice <= 1 {
                type_ = u.text("itemClick");
                break 'choice1;
            }
            if choice <= 2 {
                type_ = u.text("itemRollOver");
                break 'choice1;
            }
            if choice <= 3 {
                type_ = u.text("itemRollOut");
                break 'choice1;
            }
            if choice <= 4 {
                type_ = u.text("itemDoubleClick");
                break 'choice1;
            }
            if choice <= 5 {
                return Ok(Flag(true));
            }
        }
        let renderer = u.cast(
            u.get(event, "currentTarget")?,
            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
        );
        let mut controller_idx = Number(0.0);
        if u.is(event, u.class("scaleform.clik.events.ButtonEvent")?) {
            controller_idx = Number(f64::from(u.int(u.get(
                u.cast(event, u.class("scaleform.clik.events.ButtonEvent")?),
                "controllerIdx",
            )?) as u32));
        } else if u.is(event, u.class("scaleform.gfx.MouseEventEx")?) {
            controller_idx = Number(f64::from(u.int(u.get(
                u.cast(event, u.class("scaleform.gfx.MouseEventEx")?),
                "mouseIdx",
            )?) as u32));
        }
        let mut button_idx = Number(0.0);
        if u.is(event, u.class("scaleform.clik.events.ButtonEvent")?) {
            button_idx = Number(f64::from(u.int(u.get(
                u.cast(event, u.class("scaleform.clik.events.ButtonEvent")?),
                "buttonIdx",
            )?) as u32));
        } else if u.is(event, u.class("scaleform.gfx.MouseEventEx")?) {
            button_idx = Number(f64::from(u.int(u.get(
                u.cast(event, u.class("scaleform.gfx.MouseEventEx")?),
                "buttonIdx",
            )?) as u32));
        }
        let mut is_keyboard = Flag(false);
        if u.is(event, u.class("scaleform.clik.events.ButtonEvent")?) {
            is_keyboard = Flag(u.truth(u.get(
                u.cast(event, u.class("scaleform.clik.events.ButtonEvent")?),
                "isKeyboard",
            )?));
        }
        let new_event = u.construct(
            u.class("scaleform.clik.events.ListEvent")?,
            &[
                type_,
                Flag(false),
                Flag(true),
                u.get(renderer, "index")?,
                Number(0.0),
                u.get(renderer, "index")?,
                renderer,
                u.at(u.get(this, "dataProvider")?, u.get(renderer, "index")?)?,
                controller_idx,
                button_idx,
                is_keyboard,
            ],
        )?;
        Ok(Flag(u.truth(u.send(
            this,
            "dispatchEvent",
            &[new_event],
        )?)))
    }

    fn handle_data_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn handle_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let index = Number(u.number(u.get(
            u.cast(
                u.get(event, "currentTarget")?,
                u.class("scaleform.clik.interfaces.IListItemRenderer")?,
            ),
            "index",
        )?));
        if u.truth(u.builtin(Builtin::IsNan, &[index])?) {
            return Ok(Undefined);
        }
        if u.truth(u.send(this, "dispatchItemEvent", &[event])?) {
            u.set(this, "selectedIndex", index)?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_wheel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !(u.truth(u.get(this, "isScroll")?)) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "scrollList",
            &[
                if u.compare(u.get(event, "delta")?, Number(0.0), Comparison::Greater) {
                    Number(1.0)
                } else {
                    Number(-1.0)
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn scroll_list(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rest = u.list(args.get(0..).unwrap_or_default());

        let frame_label: Value;
        let mut candidate: Value;
        if u.equals(u.get(rest, "length")?, Number(1.0)) {
            frame_label = u.coerce(
                u.send(u.at(rest, Number(0.0))?, "toString", &[])?,
                Kind::String,
            );
            if (!u.equals(u.get(this, "_state")?, frame_label))
                && (u.truth(u.at(u.get(this, "_labelHash")?, frame_label)?))
            {
                u.set(this, "_state", u.set(this, "_newFrame", frame_label)?)?;
                u.send(this, "invalidateState", &[])?;
            }
            return Ok(Undefined);
        }
        let count = Number(f64::from(u.int(u.get(rest, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            candidate = u.coerce(u.send(u.at(rest, i)?, "toString", &[])?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, candidate)?) {
                u.set(this, "_state", u.set(this, "_newFrame", candidate)?)?;
                u.send(this, "invalidateState", &[])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "isScroll", Flag(true))?;
        u.set(this, "_selectedIndex", Number(-1.0))?;
        u.set(this, "_newSelectedIndex", Number(-1.0))?;
        u.set(this, "_labelField", u.text("label"))?;
        u.set(this, "_itemRendererName", u.text("DefaultListItemRenderer"))?;
        u.set(this, "_state", u.text("default"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod drag_slot {
    use super::*;
    pub const DRAG_SLOT: Panel = Panel {
        name: "scaleform.clik.controls.DragSlot",
        base: "scaleform.clik.controls.ToolTip",
        interfaces: &["scaleform.clik.interfaces.IDragSlot"],
        shared: &[],
        instance: &[
            Field("_mouseDownX", Kind::Number),
            Field("_mouseDownY", Kind::Number),
            Field("_content", Kind::Reference),
            Field("_stageRef", Kind::Reference),
            Field("_newFrame", Kind::String),
            Field("_descriptor", Kind::Uint),
            Field("_stateMap", Kind::Reference),
            Field("_state", Kind::String),
            Field("dragEnabled", Kind::Boolean),
            Field("contentCanvas", Kind::Reference),
            Read("data", get_data),
            Write("data", set_data),
            Read("content", get_content),
            Write("content", set_content),
            Read("descriptor", get_descriptor),
            Write("descriptor", set_descriptor),
            Method("setStage", set_stage),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("toString", to_string),
            Method("handleMouseOver", handle_mouse_over),
            Method("handleMouseDown", handle_mouse_down),
            Method("handleMouseRollOver", handle_mouse_roll_over),
            Method("handleMouseRollOut", handle_mouse_roll_out),
            Method("cleanupDragListeners", cleanup_drag_listeners),
            Method("handleMouseMove", handle_mouse_move),
            Method("handleMouseUp", handle_mouse_up),
            Method("handleDragStartEvent", handle_drag_start_event),
            Method("handleDropEvent", handle_drop_event),
            Method("handleDragEndEvent", handle_drag_end_event),
            Method("setState", set_state),
        ],
        start: None,
        create: Some(build),
    };

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_content(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_content")
    }

    fn set_content(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !u.equals(value, u.get(this, "_content")?) {
            if u.truth(u.get(this, "_content")?)
                && u.truth(u.send(
                    u.get(this, "contentCanvas")?,
                    "contains",
                    &[u.get(this, "_content")?],
                )?)
            {
                u.send(
                    u.get(this, "contentCanvas")?,
                    "removeChild",
                    &[u.get(this, "_content")?],
                )?;
            }
            u.set(this, "_content", value)?;
            if u.get(this, "_content")?.missing() {
                return Ok(Undefined);
            }
            if !u.equals(u.get(this, "_content")?, this) {
                u.set(u.get(this, "_content")?, "x", Number(0.0))?;
                u.set(u.get(this, "_content")?, "y", Number(0.0))?;
                u.send(
                    u.get(this, "contentCanvas")?,
                    "addChild",
                    &[u.get(this, "_content")?],
                )?;
                u.set(u.get(this, "_content")?, "mouseChildren", Flag(false))?;
            }
        }
        Ok(Undefined)
    }

    fn get_descriptor(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_descriptor")?) as u32)))
    }

    fn set_descriptor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_descriptor", value)?;
        Ok(Undefined)
    }

    fn set_stage(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if (u.get(this, "_stageRef")?.missing()) && (!value.missing()) {
            u.set(this, "_stageRef", value)?;
            u.send(
                u.class("scaleform.clik.managers.DragManager")?,
                "init",
                &[value],
            )?;
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "configUI", &[])?;
        let anchor = u.cast(
            u.send(this, "getChildByName", &[u.text("spriteAnchor")])?,
            u.class("Sprite")?,
        );
        if u.truth(anchor) {
            u.set(u.get(this, "contentCanvas")?, "x", u.get(anchor, "x")?)?;
            u.set(u.get(this, "contentCanvas")?, "y", u.get(anchor, "y")?)?;
        }
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                u.get(this, "handleMouseOver")?,
                Flag(true),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "handleMouseDown")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "handleMouseRollOver")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "handleMouseRollOut")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?)
            && u.truth(u.get(this, "_newFrame")?)
        {
            u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
            u.set(this, "_newFrame", Null)?;
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK DragSlot "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn handle_mouse_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(
            u.class("scaleform.clik.managers.DragManager")?,
            "inDrag",
            &[],
        )?) {
        } else {
            if !u.get(this, "content")?.missing() {}
        }
        Ok(Undefined)
    }

    fn handle_mouse_down(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.send(
            u.class("scaleform.clik.managers.DragManager")?,
            "inDrag",
            &[],
        )?)) || (!(u.truth(u.get(this, "enabled")?)))
        {
            return Ok(Undefined);
        }
        if (!u.get(this, "_content")?.missing()) && (u.truth(u.get(this, "dragEnabled")?)) {
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                    u.get(this, "handleMouseUp")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                    u.get(this, "handleMouseMove")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.set(this, "_mouseDownX", u.get(this, "mouseX")?)?;
            u.set(this, "_mouseDownY", u.get(this, "mouseY")?)?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_roll_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        u.send(this, "setState", &[u.text("over")])?;
        Ok(Undefined)
    }

    fn handle_mouse_roll_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        u.send(this, "setState", &[u.text("out")])?;
        Ok(Undefined)
    }

    fn cleanup_drag_listeners(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "handleMouseUp")?,
                Flag(false),
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "handleMouseMove")?,
                Flag(false),
            ],
        )?;
        u.set(this, "_mouseDownX", Undefined)?;
        u.set(this, "_mouseDownY", Undefined)?;
        Ok(Undefined)
    }

    fn handle_mouse_move(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let drag_start_event: Value;
        if (((u.compare(
            u.get(this, "mouseX")?,
            u.plus(u.get(this, "_mouseDownX")?, Number(3.0)),
            Comparison::Greater,
        )) || (u.compare(
            u.get(this, "mouseX")?,
            Number((u.number(u.get(this, "_mouseDownX")?)) - (3.0)),
            Comparison::Less,
        ))) || (u.compare(
            u.get(this, "mouseY")?,
            u.plus(u.get(this, "_mouseDownY")?, Number(3.0)),
            Comparison::Greater,
        ))) || (u.compare(
            u.get(this, "mouseY")?,
            Number((u.number(u.get(this, "_mouseDownY")?)) - (3.0)),
            Comparison::Less,
        )) {
            u.send(this, "cleanupDragListeners", &[])?;
            drag_start_event = u.construct(
                u.class("scaleform.clik.events.DragEvent")?,
                &[
                    u.text("dragStart"),
                    u.get(this, "_data")?,
                    this,
                    Null,
                    u.get(this, "_content")?,
                ],
            )?;
            u.send(this, "dispatchEvent", &[drag_start_event])?;
            u.send(this, "handleDragStartEvent", &[drag_start_event])?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "cleanupDragListeners", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ButtonEvent")?,
                &[u.text("buttonClick")],
            )?],
        )?;
        Ok(Undefined)
    }

    fn handle_drag_start_event(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn handle_drop_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let accept_drop = Flag(true);
        if u.truth(accept_drop) {
            u.set(this, "content", u.get(e, "dragSprite")?)?;
        }
        Ok(Flag(u.truth(accept_drop)))
    }

    fn handle_drag_end_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        let was_valid_drop = Flag(u.truth(Value::arg(args, 1)));
        if u.truth(was_valid_drop) {
            u.set(this, "content", Null)?;
        } else {
            u.send(
                u.get(this, "contentCanvas")?,
                "addChild",
                &[u.get(e, "dragSprite")?],
            )?;
            u.set(u.get(e, "dragSprite")?, "x", Number(0.0))?;
            u.set(u.get(e, "dragSprite")?, "y", Number(0.0))?;
        }
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);

        let mut this_label: Value;
        u.set(this, "_state", state)?;
        let states = u.at(u.get(this, "_stateMap")?, state)?;
        if (states.missing()) || (u.equals(u.get(states, "length")?, Number(0.0))) {
            return Ok(Undefined);
        }
        let sl = Number(f64::from(u.int(u.get(states, "length")?) as u32));
        let mut j = Number(0.0);

        while u.compare(j, sl, Comparison::Less) {
            u.iteration()?;
            this_label = u.coerce(u.at(states, j)?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, this_label)?) {
                u.set(this, "_newFrame", this_label)?;
                u.send(this, "invalidateState", &[])?;
                return Ok(Undefined);
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_stateMap",
            u.record(&[
                ("up", u.list(&[u.text("up")])),
                ("over", u.list(&[u.text("over")])),
                ("down", u.list(&[u.text("down")])),
                ("release", u.list(&[u.text("release"), u.text("over")])),
                ("out", u.list(&[u.text("out"), u.text("up")])),
                ("disabled", u.list(&[u.text("disabled")])),
                ("selecting", u.list(&[u.text("selecting"), u.text("over")])),
            ]),
        )?;
        u.set(this, "dragEnabled", Flag(true))?;
        u.base_init(this, "scaleform.clik.controls.ToolTip", &[])?;
        if !(u.truth(u.get(this, "contentCanvas")?)) {
            u.set(this, "contentCanvas", u.construct(u.class("Sprite")?, &[])?)?;
            u.send(this, "addChild", &[u.get(this, "contentCanvas")?])?;
        }
        if u.truth(u.get(this, "stage")?) {
            u.send(
                u.class("scaleform.clik.managers.DragManager")?,
                "init",
                &[u.get(this, "stage")?],
            )?;
        }
        u.set(this, "trackAsMenu", Flag(true))?;
        Ok(Undefined)
    }
}

pub mod label {
    use super::*;
    pub const LABEL: Panel = Panel {
        name: "scaleform.clik.controls.Label",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("constraintsDisabled", Kind::Boolean),
            Field("_text", Kind::String),
            Field("_autoSize", Kind::String),
            Field("isHtml", Kind::Boolean),
            Field("state", Kind::String),
            Field("_newFrame", Kind::String),
            Field("textField", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("text", get_text),
            Write("text", set_text),
            Read("htmlText", get_html_text),
            Write("htmlText", set_html_text),
            Read("autoSize", get_auto_size),
            Write("autoSize", set_auto_size),
            Read("length", get_length),
            Read("defaultState", get_default_state),
            Method("appendText", append_text),
            Method("appendHtml", append_html),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("calculateWidth", calculate_width),
            Method("alignForAutoSize", align_for_auto_size),
            Method("draw", draw),
            Method("updateText", update_text),
            Method("updateAfterStateChange", update_after_state_change),
            Method("setState", set_state),
        ],
        start: None,
        create: Some(build),
    };

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.set(
                this,
                "constraints",
                u.construct(
                    u.class("scaleform.clik.utils.Constraints")?,
                    &[this, u.text("counterScale")],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(
            value,
            u.base_get(this, "scaleform.clik.core.UIComponent", "enabled")?,
        ) {
            return Ok(Undefined);
        }
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.set(this, "mouseEnabled", u.set(this, "mouseChildren", value)?)?;
        u.send(this, "setState", &[u.get(this, "defaultState")?])?;
        Ok(Undefined)
    }

    fn get_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if value.missing() {
            u.equals(value, u.text(""));
        }
        u.set(this, "isHtml", Flag(false))?;
        u.set(this, "_text", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_html_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn set_html_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if value.missing() {
            u.equals(value, u.text(""));
        }
        u.set(this, "isHtml", Flag(true))?;
        u.set(this, "_text", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_auto_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_autoSize")?, Kind::String))
    }

    fn set_auto_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(value, u.get(this, "_autoSize")?) {
            return Ok(Undefined);
        }
        u.set(this, "_autoSize", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_length(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["textField", "length"])?) as u32,
        )))
    }

    fn get_default_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if !(u.truth(u.get(this, "enabled")?)) {
                u.text("disabled")
            } else {
                if u.truth(u.get(this, "focused")?) {
                    u.text("focused")
                } else {
                    u.text("default")
                }
            },
            Kind::String,
        ))
    }

    fn append_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_text", u.plus(u.get(this, "_text")?, value))?;
        u.set(this, "isHtml", Flag(false))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn append_html(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_text", u.plus(u.get(this, "_text")?, value))?;
        u.set(this, "isHtml", Flag(true))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK Label "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textField"),
                    u.get(this, "textField")?,
                    u.get(u.class("scaleform.clik.utils.Constraints")?, "ALL")?,
                ],
            )?;
        }
        u.set(this, "focusable", Flag(false))?;
        Ok(Undefined)
    }

    fn calculate_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut element = Null;
        if (u.get(this, "constraints")?.missing()) || (u.get(this, "textField")?.missing()) {
            return Ok(Number(u.number(u.get(this, "actualWidth")?)));
        }
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            element = u.send(
                u.get(this, "constraints")?,
                "getElement",
                &[u.text("textField")],
            )?;
        }
        let w = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[u.add(&[
                u.path(this, &["textField", "textWidth"])?,
                u.get(element, "left")?,
                u.get(element, "right")?,
                Number(5.0),
            ])],
        )?));
        Ok(Number(u.number(w)))
    }

    fn align_for_auto_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let old_right: Value;
        let old_center: Value;
        if ((!(u.truth(u.get(this, "initialized")?)))
            || (u.equals(
                u.get(this, "_autoSize")?,
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            )))
            || (u.get(this, "textField")?.missing())
        {
            return Ok(Undefined);
        }
        let old_width = Number(u.number(u.get(this, "_width")?));
        let new_width =
            Number(u.number(u.set(this, "_width", u.send(this, "calculateWidth", &[])?)?));
        'choice1: {
            let case_value = u.get(this, "_autoSize")?;
            let choice = if case_value == u.get(u.class("TextFieldAutoSize")?, "RIGHT")? {
                0
            } else if case_value == u.get(u.class("TextFieldAutoSize")?, "CENTER")? {
                1
            } else {
                2
            };
            if choice == 0 {
                old_right = Number(u.number(u.plus(u.get(this, "x")?, old_width)));
                u.set(
                    this,
                    "x",
                    Number((u.number(old_right)) - (u.number(new_width))),
                )?;
                break 'choice1;
            }
            if choice <= 1 {
                old_center = Number(
                    u.number(u.plus(u.get(this, "x")?, Number((u.number(old_width)) * (0.5)))),
                );
                u.set(
                    this,
                    "x",
                    Number((u.number(old_center)) - ((u.number(new_width)) * (0.5))),
                )?;
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            if u.truth(u.get(this, "_newFrame")?) {
                u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
                u.set(this, "_newFrame", Null)?;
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
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateText", &[])?;
            if !u.equals(
                u.get(this, "autoSize")?,
                u.get(u.class("TextFieldAutoSize")?, "NONE")?,
            ) {
                u.send(this, "alignForAutoSize", &[])?;
                u.send(this, "invalidateSize", &[])?;
            }
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            if !(u.truth(u.get(this, "constraintsDisabled")?)) {
                u.send(
                    u.get(this, "constraints")?,
                    "update",
                    &[u.get(this, "_width")?, u.get(this, "_height")?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!u.get(this, "_text")?.missing()) && (!u.get(this, "textField")?.missing()) {
            if u.truth(u.get(this, "isHtml")?) {
                u.set(u.get(this, "textField")?, "htmlText", u.get(this, "_text")?)?;
            } else {
                u.set(u.get(this, "textField")?, "text", u.get(this, "_text")?)?;
            }
        }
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
                &[u.text("textField"), u.get(this, "textField")?],
            )?;
        }
        u.send(this, "updateText", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ComponentEvent")?,
                &[u.text("stateChange")],
            )?],
        )?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rest = u.list(args.get(0..).unwrap_or_default());

        let frame_label: Value;
        let mut candidate: Value;
        if u.equals(u.get(rest, "length")?, Number(1.0)) {
            frame_label = u.coerce(
                u.send(u.at(rest, Number(0.0))?, "toString", &[])?,
                Kind::String,
            );
            if (!u.equals(u.get(this, "state")?, frame_label))
                && (u.truth(u.at(u.get(this, "_labelHash")?, frame_label)?))
            {
                u.set(this, "state", u.set(this, "_newFrame", frame_label)?)?;
                u.send(this, "invalidateState", &[])?;
            }
            return Ok(Undefined);
        }
        let count = Number(f64::from(u.int(u.get(rest, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            candidate = u.coerce(u.send(u.at(rest, i)?, "toString", &[])?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, candidate)?) {
                u.set(this, "state", u.set(this, "_newFrame", candidate)?)?;
                u.send(this, "invalidateState", &[])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_autoSize", u.text("none"))?;
        u.set(this, "state", u.text("default"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod list_item_renderer {
    use super::*;
    pub const LIST_ITEM_RENDERER: Panel = Panel {
        name: "scaleform.clik.controls.ListItemRenderer",
        base: "scaleform.clik.controls.Button",
        interfaces: &["scaleform.clik.interfaces.IListItemRenderer"],
        shared: &[],
        instance: &[
            Field("_index", Kind::Uint),
            Field("_selectable", Kind::Boolean),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("index", get_index),
            Write("index", set_index),
            Read("selectable", get_selectable),
            Write("selectable", set_selectable),
            Read("selected", get_selected),
            Write("selected", set_selected),
            Method("draw", draw),
            Method("setListData", set_list_data),
            Method("setData", set_data),
            Method("toString", to_string),
            Method("configUI", config_ui),
        ],
        start: None,
        create: Some(build),
    };

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_index")?) as u32)))
    }

    fn set_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_index", value)?;
        Ok(Undefined)
    }

    fn get_selectable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_selectable")?)))
    }

    fn set_selectable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selectable", value)?;
        Ok(Undefined)
    }

    fn get_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.controls.Button",
            "selected",
        )?)))
    }

    fn set_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.Button", "selected", value)?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "draw", &[])?;
        Ok(Undefined)
    }

    fn set_list_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list_data = Value::arg(args, 0);
        u.set(this, "index", u.get(list_data, "index")?)?;
        u.set(this, "selected", u.get(list_data, "selected")?)?;
        u.set(this, "label", {
            let test = u.get(list_data, "label")?;
            if u.truth(test) { test } else { u.text("") }
        })?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.set(this, "data", data)?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK ListItemRenderer "),
                u.get(this, "index")?,
                u.text(", "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "configUI", &[])?;
        u.set(this, "focusTarget", u.get(this, "owner")?)?;
        u.set(
            this,
            "_focusable",
            u.set(
                this,
                "tabEnabled",
                u.set(
                    this,
                    "tabChildren",
                    u.set(this, "mouseChildren", Flag(false))?,
                )?,
            )?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_selectable", Flag(true))?;
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        Ok(Undefined)
    }
}

pub mod numeric_stepper {
    use super::*;
    pub const NUMERIC_STEPPER: Panel = Panel {
        name: "scaleform.clik.controls.NumericStepper",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("stepSize", Kind::Number),
            Field("constraintsDisabled", Kind::Boolean),
            Field("_maximum", Kind::Number),
            Field("_minimum", Kind::Number),
            Field("_stepSize", Kind::Number),
            Field("_value", Kind::Number),
            Field("_labelFunction", Kind::Reference),
            Field("state", Kind::String),
            Field("_newFrame", Kind::String),
            Field("textField", Kind::Reference),
            Field("nextBtn", Kind::Reference),
            Field("prevBtn", Kind::Reference),
            Field("container", Kind::Reference),
            Field("preventAutosizing", Kind::Boolean),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("maximum", get_maximum),
            Write("maximum", set_maximum),
            Read("minimum", get_minimum),
            Write("minimum", set_minimum),
            Read("value", get_value),
            Write("value", set_value),
            Read("labelFunction", get_label_function),
            Write("labelFunction", set_label_function),
            Method("increment", increment),
            Method("decrement", decrement),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("handleDataChange", handle_data_change),
            Method("updateAfterStateChange", update_after_state_change),
            Method("updateLabel", update_label),
            Method("onNext", on_next),
            Method("onPrev", on_prev),
            Method("setState", set_state),
            Method("lockValue", lock_value),
        ],
        start: None,
        create: Some(build),
    };

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.set(
                this,
                "constraints",
                u.construct(
                    u.class("scaleform.clik.utils.Constraints")?,
                    &[this, u.text("counterScale")],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(
            value,
            u.base_get(this, "scaleform.clik.core.UIComponent", "enabled")?,
        ) {
            return Ok(Undefined);
        }
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.set(this, "mouseEnabled", u.set(this, "tabEnabled", value)?)?;
        u.send(
            this,
            "gotoAndPlay",
            &[if u.truth(value) {
                if u.compare(u.get(this, "_focused")?, Number(0.0), Comparison::Greater) {
                    u.text("focused")
                } else {
                    u.text("default")
                }
            } else {
                u.text("disabled")
            }],
        )?;
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        u.send(this, "updateAfterStateChange", &[])?;
        u.set(
            u.get(this, "prevBtn")?,
            "enabled",
            u.set(u.get(this, "nextBtn")?, "enabled", value)?,
        )?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "focusable", value)?;
        Ok(Undefined)
    }

    fn get_maximum(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_maximum")?)))
    }

    fn set_maximum(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_maximum", value)?;
        _ = Number(u.number(u.get(this, "_value")?));
        Ok(Undefined)
    }

    fn get_minimum(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_minimum")?)))
    }

    fn set_minimum(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_minimum", value)?;
        _ = Number(u.number(u.get(this, "_value")?));
        Ok(Undefined)
    }

    fn get_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_value")?)))
    }

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut v = Number(u.number(Value::arg(args, 0)));

        v = Number(u.number(u.send(this, "lockValue", &[v])?));
        if u.equals(v, u.get(this, "_value")?) {
            return Ok(Undefined);
        }
        let previous_value = Number(u.number(u.get(this, "_value")?));
        u.set(this, "_value", v)?;
        if u.truth(u.get(this, "initialized")?) {
            u.send(
                this,
                "dispatchEventAndSound",
                &[u.construct(
                    u.class("scaleform.clik.events.IndexEvent")?,
                    &[
                        u.text("clikIndexChange"),
                        Flag(true),
                        Flag(false),
                        u.get(this, "value")?,
                        previous_value,
                        Null,
                    ],
                )?],
            )?;
        }
        u.send(this, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn get_label_function(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_labelFunction")
    }

    fn set_label_function(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_labelFunction", value)?;
        u.send(this, "updateLabel", &[])?;
        Ok(Undefined)
    }

    fn increment(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onNext", &[Null])?;
        Ok(Undefined)
    }

    fn decrement(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onPrev", &[Null])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        let key_press = Flag(u.truth({
            let test = Flag(u.equals(u.get(details, "value")?, u.text("keyDown")));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(details, "value")?, u.text("keyHold")))
            }
        }));
        'choice1: {
            let case_value = u.get(details, "navEquivalent")?;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?
            {
                0
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?
            {
                1
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "HOME")?
            {
                2
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "END")?
            {
                3
            } else {
                4
            };
            if choice == 0 {
                if u.compare(
                    u.get(this, "_value")?,
                    u.get(this, "_maximum")?,
                    Comparison::Less,
                ) {
                    if u.truth(key_press) {
                        u.send(this, "onNext", &[Null])?;
                    }
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.compare(
                    u.get(this, "_value")?,
                    u.get(this, "_minimum")?,
                    Comparison::Greater,
                ) {
                    if u.truth(key_press) {
                        u.send(this, "onPrev", &[Null])?;
                    }
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 2 {
                if !(u.truth(key_press)) {
                    u.set(this, "value", u.get(this, "_minimum")?)?;
                }
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
            if choice <= 3 {
                if !(u.truth(key_press)) {
                    u.set(this, "value", u.get(this, "_maximum")?)?;
                }
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK NumericStepper "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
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
            u.get(this, "nextBtn")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onNext")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "prevBtn")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onPrev")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(this, "tabEnabled", u.get(this, "_focusable")?)?;
        u.set(this, "tabChildren", Flag(false))?;
        if !u.get(this, "textField")?.missing() {
            u.set(
                u.get(this, "textField")?,
                "tabEnabled",
                u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?,
            )?;
        }
        if !u.get(this, "container")?.missing() {
            u.set(
                u.get(this, "container")?,
                "tabEnabled",
                u.set(u.get(this, "container")?, "mouseEnabled", Flag(false))?,
            )?;
        }
        u.set(
            u.get(this, "prevBtn")?,
            "autoRepeat",
            u.set(u.get(this, "nextBtn")?, "autoRepeat", Flag(true))?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "focusable",
            u.set(u.get(this, "nextBtn")?, "focusable", Flag(false))?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "focusTarget",
            u.set(u.get(this, "nextBtn")?, "focusTarget", this)?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "tabEnabled",
            u.set(u.get(this, "nextBtn")?, "tabEnabled", Flag(false))?,
        )?;
        u.set(
            u.get(this, "prevBtn")?,
            "mouseEnabled",
            u.set(u.get(this, "nextBtn")?, "mouseEnabled", Flag(true))?,
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            if u.truth(u.get(this, "_newFrame")?) {
                u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
                u.set(this, "_newFrame", Null)?;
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
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateLabel", &[])?;
            u.set(
                u.get(this, "prevBtn")?,
                "enabled",
                Flag(u.compare(
                    u.get(this, "_value")?,
                    u.get(this, "_minimum")?,
                    Comparison::Greater,
                )),
            )?;
            u.set(
                u.get(this, "nextBtn")?,
                "enabled",
                Flag(u.compare(
                    u.get(this, "_value")?,
                    u.get(this, "_maximum")?,
                    Comparison::Less,
                )),
            )?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            if !(u.truth(u.get(this, "preventAutosizing")?)) {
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
                    &[u.get(this, "_width")?, u.get(this, "_height")?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
            u.send(this, "setState", &[u.text("focused"), u.text("default")])?;
        } else {
            u.send(this, "setState", &[u.text("default")])?;
        }
        u.send(this, "updateAfterStateChange", &[])?;
        u.set(
            u.get(this, "prevBtn")?,
            "displayFocus",
            u.set(
                u.get(this, "nextBtn")?,
                "displayFocus",
                Flag(u.compare(u.get(this, "_focused")?, Number(0.0), Comparison::Greater)),
            )?,
        )?;
        Ok(Undefined)
    }

    fn handle_data_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidateSize", &[])?;
        u.send(this, "updateLabel", &[])?;
        if !u.get(this, "textField")?.missing() {
            u.set(
                u.get(this, "textField")?,
                "tabEnabled",
                u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?,
            )?;
        }
        if !u.get(this, "container")?.missing() {
            u.set(
                u.get(this, "container")?,
                "tabEnabled",
                u.set(u.get(this, "container")?, "mouseEnabled", Flag(false))?,
            )?;
        }
        if (!u.get(this, "constraints")?.missing())
            && (!(u.truth(u.get(this, "constraintsDisabled")?)))
        {
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("textField"), u.get(this, "textField")?],
            )?;
        }
        Ok(Undefined)
    }

    fn update_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut label = u.coerce(
            u.send(u.get(this, "_value")?, "toString", &[])?,
            Kind::String,
        );
        if !u.get(this, "_labelFunction")?.missing() {
            label = u.coerce(
                u.send(this, "_labelFunction", &[u.get(this, "_value")?])?,
                Kind::String,
            );
        }
        u.set(u.get(this, "textField")?, "text", label)?;
        Ok(Undefined)
    }

    fn on_next(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "value",
            u.plus(u.get(this, "_value")?, u.get(this, "stepSize")?),
        )?;
        Ok(Undefined)
    }

    fn on_prev(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "value",
            Number((u.number(u.get(this, "_value")?)) - (u.number(u.get(this, "stepSize")?))),
        )?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rest = u.list(args.get(0..).unwrap_or_default());

        let frame_label: Value;
        let mut candidate: Value;
        if u.equals(u.get(rest, "length")?, Number(1.0)) {
            frame_label = u.coerce(
                u.send(u.at(rest, Number(0.0))?, "toString", &[])?,
                Kind::String,
            );
            if (!u.equals(u.get(this, "state")?, frame_label))
                && (u.truth(u.at(u.get(this, "_labelHash")?, frame_label)?))
            {
                u.set(this, "state", u.set(this, "_newFrame", frame_label)?)?;
                u.send(this, "invalidateState", &[])?;
            }
            return Ok(Undefined);
        }
        let count = Number(f64::from(u.int(u.get(rest, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            candidate = u.coerce(u.send(u.at(rest, i)?, "toString", &[])?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, candidate)?) {
                u.set(this, "state", u.set(this, "_newFrame", candidate)?)?;
                u.send(this, "invalidateState", &[])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn lock_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let new_val = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                u.get(this, "_minimum")?,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        u.get(this, "_maximum")?,
                        Number(
                            (u.number(u.get(this, "stepSize")?))
                                * (u.number(u.send(
                                    u.class("Math")?,
                                    "round",
                                    &[Number(
                                        (u.number(value)) / (u.number(u.get(this, "stepSize")?)),
                                    )],
                                )?)),
                        ),
                    ],
                )?,
            ],
        )?));
        Ok(Number(u.number(new_val)))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "stepSize", Number(1.0))?;
        u.set(this, "_maximum", Number(10.0))?;
        u.set(this, "_minimum", Number(0.0))?;
        u.set(this, "_value", Number(0.0))?;
        u.set(this, "state", u.text("default"))?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod scroll_bar {
    use super::*;
    pub const SCROLL_BAR: Panel = Panel {
        name: "scaleform.clik.controls.ScrollBar",
        base: "scaleform.clik.controls.ScrollIndicator",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("trackScrollPageSize", Kind::Number),
            Field("_dragOffset", Kind::Reference),
            Field("_trackMode", Kind::String),
            Field("_trackScrollPosition", Kind::Number),
            Field("_trackDragMouseIndex", Kind::Number),
            Field("upArrow", Kind::Reference),
            Field("downArrow", Kind::Reference),
            Method("initialize", initialize),
            Method("preInitialize", pre_initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("position", get_position),
            Write("position", set_position),
            Read("trackMode", get_track_mode),
            Write("trackMode", set_track_mode),
            Read("availableHeight", get_available_height),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("scrollUp", scroll_up),
            Method("scrollDown", scroll_down),
            Method("drawLayout", draw_layout),
            Method("updateThumb", update_thumb),
            Method("updateThumbPosition", update_thumb_position),
            Method("handleUpArrowClick", handle_up_arrow_click),
            Method("handleUpArrowPress", handle_up_arrow_press),
            Method("handleDownArrowClick", handle_down_arrow_click),
            Method("handleDownArrowPress", handle_down_arrow_press),
            Read("isDragging", get_is_dragging),
            Method("resetDragOffset", reset_drag_offset),
            Method("handleThumbPress", handle_thumb_press),
            Method("doDrag", do_drag),
            Method("endDrag", end_drag),
            Method("handleTrackPress", handle_track_press),
            Method("handleTrackClick", handle_track_click),
            Method("updateScrollTarget", update_scroll_target),
            Method("handleMouseWheel", handle_mouse_wheel),
            Method("changeFocus", change_focus),
        ],
        start: None,
        create: Some(build),
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ScrollIndicator",
            "initialize",
            &[],
        )?;
        let saved_rotation = Number(u.number(u.get(this, "rotation")?));
        u.set(this, "rotation", Number(0.0))?;
        if u.truth(u.get(this, "downArrow")?) {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[u.text("downArrow"), u.get(this, "downArrow")?, Number(8.0)],
            )?;
        }
        u.send(
            u.get(this, "constraints")?,
            "addElement",
            &[
                u.text("track"),
                u.get(this, "track")?,
                Number(f64::from(4_i32 | 8_i32)),
            ],
        )?;
        u.set(this, "rotation", saved_rotation)?;
        Ok(Undefined)
    }

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "constraints",
            u.construct(
                u.class("scaleform.clik.utils.Constraints")?,
                &[this, u.text("reflow")],
            )?,
        )?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.controls.ScrollIndicator",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "enabled")?, value) {
            return Ok(Undefined);
        }
        u.base_set(
            this,
            "scaleform.clik.controls.ScrollIndicator",
            "enabled",
            value,
        )?;
        u.send(
            this,
            "gotoAndPlay",
            &[if u.truth(u.get(this, "enabled")?) {
                u.text("default")
            } else {
                u.text("disabled")
            }],
        )?;
        u.send(this, "invalidate", &[u.text("state")])?;
        Ok(Undefined)
    }

    fn get_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_position")?)))
    }

    fn set_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        value = Number(u.number(u.send(u.class("Math")?, "round", &[value])?));
        if u.equals(value, u.get(this, "position")?) {
            return Ok(Undefined);
        }
        u.base_set(
            this,
            "scaleform.clik.controls.ScrollIndicator",
            "position",
            value,
        )?;
        u.send(this, "updateScrollTarget", &[])?;
        Ok(Undefined)
    }

    fn get_track_mode(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_trackMode")?, Kind::String))
    }

    fn set_track_mode(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(value, u.get(this, "_trackMode")?) {
            return Ok(Undefined);
        }
        u.set(this, "_trackMode", value)?;
        if u.truth(u.get(this, "initialized")?) {
            u.set(
                u.get(this, "track")?,
                "autoRepeat",
                Flag(u.equals(u.get(this, "trackMode")?, u.text("scrollPage"))),
            )?;
        }
        Ok(Undefined)
    }

    fn get_available_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.add(&[
            Number(
                (u.number(u.path(this, &["track", "height"])?))
                    - (u.number(u.path(this, &["thumb", "height"])?)),
            ),
            u.get(this, "offsetBottom")?,
            u.get(this, "offsetTop")?,
        ]))))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK ScrollBar "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ScrollIndicator",
            "configUI",
            &[],
        )?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", u.get(this, "enabled")?)?,
        )?;
        u.set(
            this,
            "tabEnabled",
            u.set(this, "tabChildren", u.get(this, "_focusable")?)?,
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                u.get(this, "handleMouseWheel")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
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
        if u.truth(u.get(this, "upArrow")?) {
            u.send(
                u.get(this, "upArrow")?,
                "addEventListener",
                &[
                    u.text("buttonClick"),
                    u.get(this, "handleUpArrowClick")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "upArrow")?,
                "addEventListener",
                &[
                    u.text("buttonPress"),
                    u.get(this, "handleUpArrowPress")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.set(u.get(this, "upArrow")?, "focusTarget", this)?;
            u.set(u.get(this, "upArrow")?, "autoRepeat", Flag(true))?;
        }
        if u.truth(u.get(this, "downArrow")?) {
            u.send(
                u.get(this, "downArrow")?,
                "addEventListener",
                &[
                    u.text("buttonClick"),
                    u.get(this, "handleDownArrowClick")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "downArrow")?,
                "addEventListener",
                &[
                    u.text("buttonPress"),
                    u.get(this, "handleDownArrowPress")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.set(u.get(this, "downArrow")?, "focusTarget", this)?;
            u.set(u.get(this, "downArrow")?, "autoRepeat", Flag(true))?;
        }
        u.send(
            u.get(this, "thumb")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "handleThumbPress")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(u.get(this, "thumb")?, "focusTarget", this)?;
        u.set(u.get(this, "thumb")?, "lockDragStateChange", Flag(true))?;
        u.send(
            u.get(this, "track")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "handleTrackPress")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "track")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "handleTrackClick")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.is(
            u.get(this, "track")?,
            u.class("scaleform.clik.core.UIComponent")?,
        ) {
            u.set(
                u.cast(
                    u.get(this, "track")?,
                    u.class("scaleform.clik.core.UIComponent")?,
                ),
                "focusTarget",
                this,
            )?;
        }
        u.set(
            u.get(this, "track")?,
            "autoRepeat",
            Flag(u.equals(u.get(this, "trackMode")?, u.text("scrollPage"))),
        )?;
        Ok(Undefined)
    }

    fn scroll_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "position",
            Number(
                (u.number(u.get(this, "position")?)) - (u.number(u.get(this, "_pageScrollSize")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn scroll_down(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "position",
            u.plus(u.get(this, "position")?, u.get(this, "_pageScrollSize")?),
        )?;
        Ok(Undefined)
    }

    fn draw_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let width_ratio: Value;
        u.set(
            u.get(this, "thumb")?,
            "y",
            Number(
                (u.number(u.path(this, &["track", "y"])?)) - (u.number(u.get(this, "offsetTop")?)),
            ),
        )?;
        if u.truth(u.get(this, "isHorizontal")?) {
            u.send(
                u.get(this, "constraints")?,
                "update",
                &[u.get(this, "_height")?, u.get(this, "_width")?],
            )?;
        } else {
            u.send(
                u.get(this, "constraints")?,
                "update",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
        }
        if (u.truth(u.get(this, "isHorizontal")?))
            && (!u.equals(u.get(this, "actualWidth")?, u.get(this, "width")?))
        {
            width_ratio =
                Number((u.number(u.get(this, "width")?)) / (u.number(u.get(this, "actualWidth")?)));
            u.set(this, "scaleY", width_ratio)?;
        }
        Ok(Undefined)
    }

    fn update_thumb(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let total_range = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                u.plus(
                    Number(
                        (u.number(u.get(this, "_maxPosition")?))
                            - (u.number(u.get(this, "_minPosition")?)),
                    ),
                    u.get(this, "_pageSize")?,
                ),
            ],
        )?));
        let track_length = Number(u.number(u.add(&[
            u.path(this, &["track", "height"])?,
            u.get(this, "offsetTop")?,
            u.get(this, "offsetBottom")?,
        ])));
        if u.compare(
            u.get(this, "_pageSize")?,
            total_range,
            Comparison::GreaterEqual,
        ) {
            u.set(
                u.get(this, "thumb")?,
                "height",
                u.get(this, "_minThumbSize")?,
            )?;
        } else {
            u.set(
                u.get(this, "thumb")?,
                "height",
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        u.get(this, "_minThumbSize")?,
                        u.send(
                            u.class("Math")?,
                            "min",
                            &[
                                track_length,
                                Number(
                                    ((u.number(u.get(this, "_pageSize")?))
                                        / (u.number(total_range)))
                                        * (u.number(track_length)),
                                ),
                            ],
                        )?,
                    ],
                )?,
            )?;
        }
        if u.is(
            u.get(this, "thumb")?,
            u.class("scaleform.clik.core.UIComponent")?,
        ) {
            u.send(
                u.cast(
                    u.get(this, "thumb")?,
                    u.class("scaleform.clik.core.UIComponent")?,
                ),
                "validateNow",
                &[],
            )?;
        }
        u.send(this, "updateThumbPosition", &[])?;
        Ok(Undefined)
    }

    fn update_thumb_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let percent = Number(
            ((u.number(u.get(this, "_position")?)) - (u.number(u.get(this, "_minPosition")?)))
                / ((u.number(u.get(this, "_maxPosition")?))
                    - (u.number(u.get(this, "_minPosition")?))),
        );
        let min_y = Number(
            (u.number(u.path(this, &["track", "y"])?)) - (u.number(u.get(this, "offsetTop")?)),
        );
        let thumb_y = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[u.plus(
                Number((u.number(percent)) * (u.number(u.get(this, "availableHeight")?))),
                min_y,
            )],
        )?));
        u.set(
            u.get(this, "thumb")?,
            "y",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    min_y,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.plus(
                                Number(
                                    (u.number(u.plus(
                                        u.path(this, &["track", "y"])?,
                                        u.path(this, &["track", "height"])?,
                                    ))) - (u.number(u.path(this, &["thumb", "height"])?)),
                                ),
                                u.get(this, "offsetBottom")?,
                            ),
                            thumb_y,
                        ],
                    )?,
                ],
            )?,
        )?;
        u.set(
            u.get(this, "thumb")?,
            "visible",
            Flag(
                !(u.truth({
                    let test = {
                        let test = {
                            let test = u.builtin(Builtin::IsNan, &[percent])?;
                            if u.truth(test) {
                                test
                            } else {
                                u.builtin(Builtin::IsNan, &[u.get(this, "_pageSize")?])?
                            }
                        };
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.compare(
                                u.get(this, "_maxPosition")?,
                                Number(0.0),
                                Comparison::LessEqual,
                            ))
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(this, "_maxPosition")?, Number(f64::INFINITY)))
                    }
                })),
            ),
        )?;
        let is_scrollable = Flag(u.truth({
            let test = u.path(this, &["thumb", "visible"])?;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "enabled")?
            }
        }));
        if u.truth(u.get(this, "upArrow")?) {
            u.set(u.get(this, "upArrow")?, "enabled", {
                let test = is_scrollable;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.get(this, "_position")?,
                        u.get(this, "_minPosition")?,
                        Comparison::Greater,
                    ))
                }
            })?;
            u.send(u.get(this, "upArrow")?, "validateNow", &[])?;
        }
        if u.truth(u.get(this, "downArrow")?) {
            u.set(u.get(this, "downArrow")?, "enabled", {
                let test = is_scrollable;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.get(this, "_position")?,
                        u.get(this, "_maxPosition")?,
                        Comparison::Less,
                    ))
                }
            })?;
            u.send(u.get(this, "downArrow")?, "validateNow", &[])?;
        }
        u.set(
            u.get(this, "track")?,
            "enabled",
            u.set(u.get(this, "track")?, "mouseEnabled", is_scrollable)?,
        )?;
        Ok(Undefined)
    }

    fn handle_up_arrow_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.truth(u.get(event, "isRepeat")?) {
            u.send(this, "scrollUp", &[])?;
        }
        Ok(Undefined)
    }

    fn handle_up_arrow_press(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "scrollUp", &[])?;
        Ok(Undefined)
    }

    fn handle_down_arrow_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.truth(u.get(event, "isRepeat")?) {
            u.send(this, "scrollDown", &[])?;
        }
        Ok(Undefined)
    }

    fn handle_down_arrow_press(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "scrollDown", &[])?;
        Ok(Undefined)
    }

    fn get_is_dragging(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_isDragging")?)))
    }

    fn reset_drag_offset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_dragOffset",
            u.construct(
                u.class("Point")?,
                &[
                    Number(0.0),
                    Number(
                        (u.number(u.get(this, "mouseY")?))
                            - (u.number(u.path(this, &["thumb", "y"])?)),
                    ),
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn handle_thumb_press(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_isDragging")?) {
            return Ok(Undefined);
        }
        u.set(this, "_isDragging", Flag(true))?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "doDrag")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "endDrag")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(
            this,
            "_dragOffset",
            u.construct(
                u.class("Point")?,
                &[
                    Number(0.0),
                    Number(
                        (u.number(u.get(this, "mouseY")?))
                            - (u.number(u.path(this, &["thumb", "y"])?)),
                    ),
                ],
            )?,
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "SELECT")?])?],
        )?;
        Ok(Undefined)
    }

    fn do_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let percent = Number(
            (((u.number(u.get(this, "mouseY")?))
                - (u.number(u.path(this, &["_dragOffset", "y"])?)))
                - (u.number(u.path(this, &["track", "y"])?)))
                / (u.number(u.get(this, "availableHeight")?)),
        );
        u.set(
            this,
            "position",
            u.plus(
                u.get(this, "_minPosition")?,
                Number(
                    (u.number(percent))
                        * ((u.number(u.get(this, "_maxPosition")?))
                            - (u.number(u.get(this, "_minPosition")?))),
                ),
            ),
        )?;
        Ok(Undefined)
    }

    fn end_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "doDrag")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "endDrag")?,
            ],
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "COMPLETE")?])?],
        )?;
        u.set(this, "_isDragging", Flag(false))?;
        Ok(Undefined)
    }

    fn handle_track_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let percent: Value;
        if (u.truth(u.get(event, "shiftKey")?))
            || (u.equals(u.get(this, "trackMode")?, u.text("scrollToCursor")))
        {
            percent = Number(
                (((u.number(u.get(this, "mouseY")?))
                    - ((u.number(u.path(this, &["thumb", "height"])?)) / (2.0)))
                    - (u.number(u.path(this, &["track", "y"])?)))
                    / (u.number(u.get(this, "availableHeight")?)),
            );
            u.set(
                this,
                "position",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[u.plus(
                        Number(
                            (u.number(percent))
                                * ((u.number(u.get(this, "_maxPosition")?))
                                    - (u.number(u.get(this, "_minPosition")?))),
                        ),
                        u.get(this, "_minPosition")?,
                    )],
                )?,
            )?;
            u.send(
                u.get(this, "thumb")?,
                "dispatchEvent",
                &[u.construct(
                    u.class("MouseEvent")?,
                    &[u.get(u.class("MouseEvent")?, "MOUSE_OVER")?],
                )?],
            )?;
            u.send(
                u.get(this, "thumb")?,
                "dispatchEvent",
                &[u.construct(
                    u.class("MouseEvent")?,
                    &[u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?],
                )?],
            )?;
            u.send(this, "handleThumbPress", &[event])?;
            u.set(
                this,
                "_dragOffset",
                u.construct(
                    u.class("Point")?,
                    &[
                        Number(0.0),
                        Number((u.number(u.path(this, &["thumb", "height"])?)) / (2.0)),
                    ],
                )?,
            )?;
        }
        if (u.truth(u.get(this, "_isDragging")?))
            || (u.equals(
                u.get(this, "position")?,
                u.get(this, "_trackScrollPosition")?,
            ))
        {
            return Ok(Undefined);
        }
        if (u.compare(
            u.get(this, "mouseY")?,
            u.path(this, &["thumb", "y"])?,
            Comparison::Greater,
        )) && (u.compare(
            u.get(this, "mouseY")?,
            u.plus(
                u.path(this, &["thumb", "y"])?,
                u.path(this, &["thumb", "height"])?,
            ),
            Comparison::Less,
        )) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "position",
            u.plus(
                u.get(this, "position")?,
                if u.compare(
                    u.path(this, &["thumb", "y"])?,
                    u.get(this, "mouseY")?,
                    Comparison::Less,
                ) {
                    u.get(this, "trackScrollPageSize")?
                } else {
                    Number(-(u.number(u.get(this, "trackScrollPageSize")?)))
                },
            ),
        )?;
        Ok(Undefined)
    }

    fn handle_track_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.truth(u.get(event, "isRepeat")?) {
            if (u.truth(u.get(this, "_isDragging")?))
                || (u.equals(
                    u.get(this, "position")?,
                    u.get(this, "_trackScrollPosition")?,
                ))
            {
                return Ok(Undefined);
            }
            if (u.compare(
                u.get(this, "mouseY")?,
                u.path(this, &["thumb", "y"])?,
                Comparison::Greater,
            )) && (u.compare(
                u.get(this, "mouseY")?,
                u.plus(
                    u.path(this, &["thumb", "y"])?,
                    u.path(this, &["thumb", "height"])?,
                ),
                Comparison::Less,
            )) {
                return Ok(Undefined);
            }
            u.set(
                this,
                "position",
                u.plus(
                    u.get(this, "position")?,
                    if u.compare(
                        u.path(this, &["thumb", "y"])?,
                        u.get(this, "mouseY")?,
                        Comparison::Less,
                    ) {
                        u.get(this, "trackScrollPageSize")?
                    } else {
                        Number(-(u.number(u.get(this, "trackScrollPageSize")?)))
                    },
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn update_scroll_target(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.get(this, "_scrollTarget")?.missing()) || (!(u.truth(u.get(this, "enabled")?))) {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "_scrollTarget")?,
            "scrollV",
            u.get(this, "_position")?,
        )?;
        Ok(Undefined)
    }

    fn handle_mouse_wheel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.set(
            this,
            "position",
            Number(
                (u.number(u.get(this, "position")?))
                    - ((u.number(
                        if u.compare(u.get(event, "delta")?, Number(0.0), Comparison::Greater) {
                            Number(1.0)
                        } else {
                            Number(-1.0)
                        },
                    )) * (u.number(u.get(this, "_pageScrollSize")?))),
            ),
        )?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "thumb")?, "displayFocus", {
            let test = u.get(this, "_focused")?;
            if u.truth(test) {
                test
            } else {
                u.get(this, "_displayFocus")?
            }
        })?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "trackScrollPageSize", Number(1.0))?;
        u.set(this, "_trackMode", u.text("scrollPage"))?;
        u.set(this, "_trackScrollPosition", Number(-1.0))?;
        u.set(this, "_trackDragMouseIndex", Number(-1.0))?;
        u.base_init(this, "scaleform.clik.controls.ScrollIndicator", &[])?;
        Ok(Undefined)
    }
}

pub mod scroll_indicator {
    use super::*;
    pub const SCROLL_INDICATOR: Panel = Panel {
        name: "scaleform.clik.controls.ScrollIndicator",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["scaleform.clik.interfaces.IScrollBar"],
        shared: &[],
        instance: &[
            Field("direction", Kind::String),
            Field("offsetTop", Kind::Number),
            Field("offsetBottom", Kind::Number),
            Field("_isDragging", Kind::Boolean),
            Field("_maxPosition", Kind::Number),
            Field("_minPosition", Kind::Number),
            Field("_minThumbSize", Kind::Number),
            Field("_pageScrollSize", Kind::Number),
            Field("_pageSize", Kind::Number),
            Field("_position", Kind::Number),
            Field("_scrollTarget", Kind::Reference),
            Field("thumb", Kind::Reference),
            Field("track", Kind::Reference),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("position", get_position),
            Write("position", set_position),
            Read("minThumbSize", get_min_thumb_size),
            Write("minThumbSize", set_min_thumb_size),
            Read("isHorizontal", get_is_horizontal),
            Read("scrollTarget", get_scroll_target),
            Write("scrollTarget", set_scroll_target),
            Read("availableHeight", get_available_height),
            Method("setScrollProperties", set_scroll_properties),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("drawLayout", draw_layout),
            Method("updateThumb", update_thumb),
            Method("updateThumbPosition", update_thumb_position),
            Method("handleTargetScroll", handle_target_scroll),
        ],
        start: None,
        create: Some(build),
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(
            value,
            u.base_get(this, "scaleform.clik.core.UIComponent", "enabled")?,
        ) {
            return Ok(Undefined);
        }
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.send(
            this,
            "gotoAndPlay",
            &[if u.truth(u.get(this, "enabled")?) {
                u.text("default")
            } else {
                u.text("disabled")
            }],
        )?;
        Ok(Undefined)
    }

    fn get_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_position")?)))
    }

    fn set_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        value = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                u.get(this, "_minPosition")?,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[u.get(this, "_maxPosition")?, value],
                )?,
            ],
        )?));
        if u.equals(value, u.get(this, "_position")?) {
            return Ok(Undefined);
        }
        u.set(this, "_position", value)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "SCROLL")?])?],
        )?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_min_thumb_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_minThumbSize")?)))
    }

    fn set_min_thumb_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        value = Number(u.number(u.send(u.class("Math")?, "max", &[Number(1.0), value])?));
        u.set(this, "_minThumbSize", value)?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn get_is_horizontal(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(
            u.equals(u.get(this, "direction")?, u.text("horizontal")),
        ))
    }

    fn get_scroll_target(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_scrollTarget")
    }

    fn set_scroll_target(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Value::arg(args, 0);

        if u.is(value, u.class("String")?) {
            if ((!(u.truth(u.get(this, "componentInspectorSetting")?)))
                || (u.equals(u.send(value, "toString", &[])?, u.text(""))))
                || (u.get(this, "parent")?.missing())
            {
                return Ok(Undefined);
            }
            value = u.send(
                u.get(this, "parent")?,
                "getChildByName",
                &[u.send(value, "toString", &[])?],
            )?;
            if value.missing() {
                return Ok(Undefined);
            }
        }
        let old_target = u.get(this, "_scrollTarget")?;
        u.set(this, "_scrollTarget", value)?;
        if !old_target.missing() {
            u.send(
                old_target,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "SCROLL")?,
                    u.get(this, "handleTargetScroll")?,
                    Flag(false),
                ],
            )?;
            if !u.get(old_target, "scrollBar")?.missing() {
                u.set(old_target, "scrollBar", Null)?;
            }
        }
        if (u.is(value, u.class("scaleform.clik.core.UIComponent")?))
            && (u.has(u.text("scrollBar"), value))
        {
            u.set(value, "scrollBar", this)?;
            return Ok(Undefined);
        }
        if u.get(this, "_scrollTarget")?.missing() {
            u.set(this, "tabEnabled", Flag(true))?;
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_scrollTarget")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "SCROLL")?,
                u.get(this, "handleTargetScroll")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.is(
            u.get(this, "_scrollTarget")?,
            u.class("scaleform.clik.core.UIComponent")?,
        ) {
            u.set(
                this,
                "focusTarget",
                u.cast(
                    u.get(this, "_scrollTarget")?,
                    u.class("scaleform.clik.core.UIComponent")?,
                ),
            )?;
        }
        u.set(this, "tabEnabled", Flag(false))?;
        u.send(this, "handleTargetScroll", &[Null])?;
        u.send(this, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn get_available_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let thumb_height = Number(u.number(
            if u.truth(u.builtin(Builtin::IsNan, &[u.path(this, &["thumb", "height"])?])?) {
                Number(0.0)
            } else {
                u.path(this, &["thumb", "height"])?
            },
        ));
        Ok(Number(u.number(u.add(&[
            Number(
                (u.number(if u.truth(u.get(this, "isHorizontal")?) {
                    u.get(this, "_width")?
                } else {
                    u.get(this, "_height")?
                })) - (u.number(thumb_height)),
            ),
            u.get(this, "offsetBottom")?,
            u.get(this, "offsetTop")?,
        ]))))
    }

    fn set_scroll_properties(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let page_size = Number(u.number(Value::arg(args, 0)));
        let min_position = Number(u.number(Value::arg(args, 1)));
        let max_position = Number(u.number(Value::arg(args, 2)));
        let page_scroll_size = Number(u.number(args.get(3).copied().unwrap_or(Number(f64::NAN))));
        u.set(this, "_pageSize", page_size)?;
        if !(u.truth(u.builtin(Builtin::IsNan, &[page_scroll_size])?)) {
            u.set(this, "_pageScrollSize", page_scroll_size)?;
        }
        u.set(this, "_minPosition", min_position)?;
        u.set(this, "_maxPosition", max_position)?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        if u.equals(u.get(details, "value")?, u.text("keyUp")) {
            return Ok(Undefined);
        }
        let is_horizontal = Flag(u.equals(u.get(this, "direction")?, u.text("horizontal")));
        'choice1: {
            let case_value = u.get(details, "navEquivalent")?;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "UP")?
            {
                0
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "DOWN")?
            {
                1
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?
            {
                2
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?
            {
                3
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "HOME")?
            {
                4
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "END")?
            {
                5
            } else {
                6
            };
            if choice == 0 {
                if u.truth(is_horizontal) {
                    return Ok(Undefined);
                }
                u.set(
                    this,
                    "position",
                    Number((u.number(u.get(this, "position")?)) - (1.0)),
                )?;
                break 'choice1;
            }
            if choice <= 1 {
                if u.truth(is_horizontal) {
                    return Ok(Undefined);
                }
                u.set(
                    this,
                    "position",
                    u.plus(u.get(this, "position")?, Number(1.0)),
                )?;
                break 'choice1;
            }
            if choice <= 2 {
                if !(u.truth(is_horizontal)) {
                    return Ok(Undefined);
                }
                u.set(
                    this,
                    "position",
                    Number((u.number(u.get(this, "position")?)) - (1.0)),
                )?;
                break 'choice1;
            }
            if choice <= 3 {
                if !(u.truth(is_horizontal)) {
                    return Ok(Undefined);
                }
                u.set(
                    this,
                    "position",
                    u.plus(u.get(this, "position")?, Number(1.0)),
                )?;
                break 'choice1;
            }
            if choice <= 4 {
                u.set(this, "position", Number(0.0))?;
                break 'choice1;
            }
            if choice <= 5 {
                u.set(this, "position", u.get(this, "_maxPosition")?)?;
                break 'choice1;
            }
            if choice <= 6 {
                return Ok(Undefined);
            }
        }
        u.set(event, "handled", Flag(true))?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK ScrollIndicator "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(this, "focusable", Flag(false))?;
        u.set(
            this,
            "mouseChildren",
            u.set(this, "mouseEnabled", Flag(false))?,
        )?;
        if u.get(this, "track")?.missing() {
            u.set(this, "track", u.construct(u.class("MovieClip")?, &[])?)?;
        }
        u.set(u.get(this, "thumb")?, "enabled", u.get(this, "enabled")?)?;
        u.send(this, "initSize", &[])?;
        u.set(
            this,
            "direction",
            if (!u.equals(u.get(this, "rotation")?, Number(0.0)))
                && (!u.equals(u.get(this, "rotation")?, Number(180.0)))
            {
                u.text("horizontal")
            } else {
                u.text("vertical")
            },
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let target: Value;
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            u.send(this, "drawLayout", &[])?;
            if u.is(u.get(this, "_scrollTarget")?, u.class("TextField")?) {
                target = u.cast(u.get(this, "_scrollTarget")?, u.class("TextField")?);
                u.send(
                    this,
                    "setScrollProperties",
                    &[
                        Number(
                            (u.number(u.get(target, "bottomScrollV")?))
                                - (u.number(u.get(target, "scrollV")?)),
                        ),
                        Number(1.0),
                        u.get(target, "maxScrollV")?,
                    ],
                )?;
            }
            u.send(this, "updateThumb", &[])?;
        } else if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            if u.is(u.get(this, "_scrollTarget")?, u.class("TextField")?) {
                target = u.cast(u.get(this, "_scrollTarget")?, u.class("TextField")?);
                u.send(
                    this,
                    "setScrollProperties",
                    &[
                        Number(
                            (u.number(u.get(target, "bottomScrollV")?))
                                - (u.number(u.get(target, "scrollV")?)),
                        ),
                        Number(1.0),
                        u.get(target, "maxScrollV")?,
                    ],
                )?;
            }
            u.send(this, "updateThumbPosition", &[])?;
        }
        Ok(Undefined)
    }

    fn draw_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "track")?,
            "height",
            if u.truth(u.get(this, "isHorizontal")?) {
                u.get(this, "_width")?
            } else {
                u.get(this, "_height")?
            },
        )?;
        if u.is(
            u.get(this, "track")?,
            u.class("scaleform.clik.core.UIComponent")?,
        ) {
            u.send(u.get(this, "track")?, "validateNow", &[])?;
        }
        Ok(Undefined)
    }

    fn update_thumb(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let per = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                u.plus(
                    Number(
                        (u.number(u.get(this, "_maxPosition")?))
                            - (u.number(u.get(this, "_minPosition")?)),
                    ),
                    u.get(this, "_pageSize")?,
                ),
            ],
        )?));
        let track_height = Number(u.number(u.add(&[
            if u.truth(u.get(this, "isHorizontal")?) {
                u.get(this, "_width")?
            } else {
                u.get(this, "_height")?
            },
            u.get(this, "offsetTop")?,
            u.get(this, "offsetBottom")?,
        ])));
        u.set(
            u.get(this, "thumb")?,
            "height",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    u.get(this, "_minThumbSize")?,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.get(this, "_height")?,
                            Number(
                                ((u.number(u.get(this, "_pageSize")?)) / (u.number(per)))
                                    * (u.number(track_height)),
                            ),
                        ],
                    )?,
                ],
            )?,
        )?;
        if u.is(
            u.get(this, "thumb")?,
            u.class("scaleform.clik.core.UIComponent")?,
        ) {
            u.send(
                u.cast(
                    u.get(this, "thumb")?,
                    u.class("scaleform.clik.core.UIComponent")?,
                ),
                "validateNow",
                &[],
            )?;
        }
        u.send(this, "updateThumbPosition", &[])?;
        Ok(Undefined)
    }

    fn update_thumb_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut percent = Number(
            ((u.number(u.get(this, "_position")?)) - (u.number(u.get(this, "_minPosition")?)))
                / ((u.number(u.get(this, "_maxPosition")?))
                    - (u.number(u.get(this, "_minPosition")?))),
        );
        if u.truth(u.builtin(Builtin::IsNan, &[percent])?) {
            percent = Number(0.0);
        }
        let y_pos = Number((u.number(percent)) * (u.number(u.get(this, "availableHeight")?)));
        u.set(
            u.get(this, "thumb")?,
            "y",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(-(u.number(u.get(this, "offsetTop")?))),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            Number(
                                (u.number(u.get(this, "availableHeight")?))
                                    - (u.number(u.get(this, "offsetTop")?)),
                            ),
                            y_pos,
                        ],
                    )?,
                ],
            )?,
        )?;
        u.set(
            u.get(this, "thumb")?,
            "visible",
            Flag(
                !(u.truth({
                    let test = {
                        let test = Flag(
                            u.equals(u.get(this, "_maxPosition")?, u.get(this, "_minPosition")?),
                        );
                        if u.truth(test) {
                            test
                        } else {
                            u.builtin(Builtin::IsNan, &[u.get(this, "_pageSize")?])?
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(this, "_maxPosition")?, Number(0.0)))
                    }
                })),
            ),
        )?;
        Ok(Undefined)
    }

    fn handle_target_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_isDragging")?) {
            return Ok(Undefined);
        }
        let target = u.cast(u.get(this, "_scrollTarget")?, u.class("TextField")?);
        if !target.missing() {
            u.send(
                this,
                "setScrollProperties",
                &[
                    Number(
                        (u.number(u.get(target, "bottomScrollV")?))
                            - (u.number(u.get(target, "scrollV")?)),
                    ),
                    Number(1.0),
                    u.get(target, "maxScrollV")?,
                ],
            )?;
            u.set(this, "position", u.get(target, "scrollV")?)?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "direction", u.text("vertical"))?;
        u.set(this, "offsetTop", Number(0.0))?;
        u.set(this, "offsetBottom", Number(0.0))?;
        u.set(this, "_maxPosition", Number(10.0))?;
        u.set(this, "_minPosition", Number(0.0))?;
        u.set(this, "_minThumbSize", Number(10.0))?;
        u.set(this, "_pageScrollSize", Number(1.0))?;
        u.set(this, "_position", Number(5.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod scrolling_list {
    use super::*;
    pub const SCROLLING_LIST: Panel = Panel {
        name: "scaleform.clik.controls.ScrollingList",
        base: "scaleform.clik.controls.CoreList",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("wrapping", Kind::String),
            Field("thumbOffset", Kind::Reference),
            Field("thumbSizeFactor", Kind::Number),
            Field("_rowHeight", Kind::Number),
            Field("_autoRowHeight", Kind::Number),
            Field("_rowCount", Kind::Number),
            Field("_scrollPosition", Kind::Uint),
            Field("_autoScrollBar", Kind::Boolean),
            Field("_scrollBarValue", Kind::Reference),
            Field("_margin", Kind::Number),
            Field("_padding", Kind::Reference),
            Field("_scrollBar", Kind::Reference),
            Method("initialize", initialize),
            Read("margin", get_margin),
            Write("margin", set_margin),
            Read("padding", get_padding),
            Write("padding", set_padding),
            Write("inspectablePadding", set_inspectable_padding),
            Read("scrollBar", get_scroll_bar),
            Write("scrollBar", set_scroll_bar),
            Read("scrollPosition", get_scroll_position),
            Write("scrollPosition", set_scroll_position),
            Write("selectedIndex", set_selected_index),
            Read("rowCount", get_row_count),
            Write("rowCount", set_row_count),
            Read("rowHeight", get_row_height),
            Write("rowHeight", set_row_height),
            Read("availableWidth", get_available_width),
            Read("availableHeight", get_available_height),
            Method("scrollToIndex", scroll_to_index),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("drawLayout", draw_layout),
            Method("createScrollBar", create_scroll_bar),
            Method("drawScrollBar", draw_scroll_bar),
            Method("updateScrollBar", update_scroll_bar),
            Method("changeFocus", change_focus),
            Method("refreshData", refresh_data),
            Method("updateSelectedIndex", update_selected_index),
            Method("calculateRendererTotal", calculate_renderer_total),
            Method("handleScroll", handle_scroll),
            Method("populateData", populate_data),
            Method("scrollList", scroll_list),
            Method("blockMouseWheel", block_mouse_wheel),
        ],
        start: None,
        create: Some(build),
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.CoreList", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_margin(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_margin")?)))
    }

    fn set_margin(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_margin", value)?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn get_padding(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_padding")
    }

    fn set_padding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_padding", value)?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn set_inspectable_padding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(u.get(this, "componentInspectorSetting")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "padding",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[
                    u.get(value, "top")?,
                    u.get(value, "right")?,
                    u.get(value, "bottom")?,
                    u.get(value, "left")?,
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn get_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_scrollBar")
    }

    fn set_scroll_bar(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_scrollBarValue", value)?;
        u.send(this, "invalidate", &[u.text("scrollBar")])?;
        Ok(Undefined)
    }

    fn get_scroll_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_scrollPosition")?)))
    }

    fn set_scroll_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        value = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(
                            (u.number(u.path(this, &["_dataProvider", "length"])?))
                                - (u.number(u.get(this, "_totalRenderers")?)),
                        ),
                        u.send(u.class("Math")?, "round", &[value])?,
                    ],
                )?,
            ],
        )?));
        if u.equals(u.get(this, "_scrollPosition")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_scrollPosition", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        if (u.equals(value, u.get(this, "_selectedIndex")?))
            || (u.equals(value, u.get(this, "_newSelectedIndex")?))
        {
            return Ok(Undefined);
        }
        u.set(this, "_newSelectedIndex", value)?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        Ok(Undefined)
    }

    fn get_row_count(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.get(this, "_totalRenderers")?) as u32
        )))
    }

    fn set_row_count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        _ = Number(u.number(u.get(this, "rowHeight")?));
        if u.truth(u.builtin(Builtin::IsNan, &[u.get(this, "rowHeight")?])?) {
            u.send(
                this,
                "calculateRendererTotal",
                &[
                    u.get(this, "availableWidth")?,
                    u.get(this, "availableHeight")?,
                ],
            )?;
        }
        let h = Number(u.number(u.get(this, "rowHeight")?));
        u.set(
            this,
            "height",
            u.add(&[
                Number((u.number(h)) * (u.number(value))),
                Number((u.number(u.get(this, "margin")?)) * (2.0)),
                u.path(this, &["padding", "top"])?,
                u.path(this, &["padding", "bottom"])?,
            ]),
        )?;
        Ok(Undefined)
    }

    fn get_row_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.truth(u.builtin(Builtin::IsNan, &[u.get(this, "_autoRowHeight")?])?) {
                u.get(this, "_rowHeight")?
            } else {
                u.get(this, "_autoRowHeight")?
            },
        )))
    }

    fn set_row_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        if u.equals(value, Number(0.0)) {
            value = Number(f64::NAN);
            if u.truth(u.get(this, "_inspector")?) {
                return Ok(Undefined);
            }
        }
        u.set(this, "_rowHeight", value)?;
        u.set(this, "_autoRowHeight", Number(f64::NAN))?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn get_available_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            ((u.number(u.send(u.class("Math")?, "round", &[u.get(this, "_width")?])?))
                - ((u.number(u.get(this, "margin")?)) * (2.0)))
                - (u.number(if u.truth(u.get(this, "_autoScrollBar")?) {
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[u.path(this, &["_scrollBar", "width"])?],
                    )?
                } else {
                    Number(0.0)
                })),
        ))
    }

    fn get_available_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.send(u.class("Math")?, "round", &[u.get(this, "_height")?])?))
                - ((u.number(u.get(this, "margin")?)) * (2.0)),
        ))
    }

    fn scroll_to_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if u.equals(u.get(this, "_totalRenderers")?, Number(0.0)) {
            return Ok(Undefined);
        }
        if (u.compare(
            index,
            u.get(this, "_scrollPosition")?,
            Comparison::GreaterEqual,
        )) && (u.compare(
            index,
            u.plus(
                u.get(this, "_scrollPosition")?,
                u.get(this, "_totalRenderers")?,
            ),
            Comparison::Less,
        )) {
            return Ok(Undefined);
        }
        if u.compare(index, u.get(this, "_scrollPosition")?, Comparison::Less) {
            u.set(this, "scrollPosition", index)?;
        } else {
            u.set(
                this,
                "scrollPosition",
                Number((u.number(index)) - ((u.number(u.get(this, "_totalRenderers")?)) - (1.0))),
            )?;
        }
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        let renderer = u.send(
            this,
            "getRendererAt",
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "_scrollPosition")?,
            ],
        )?;
        if !renderer.missing() {
            u.send(renderer, "handleInput", &[event])?;
            if u.truth(u.get(event, "handled")?) {
                return Ok(Undefined);
            }
        }
        let details = u.get(event, "details")?;
        let key_press = Flag(u.truth({
            let test = Flag(u.equals(u.get(details, "value")?, u.text("keyDown")));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(details, "value")?, u.text("keyHold")))
            }
        }));
        'choice1: {
            let case_value = u.get(details, "navEquivalent")?;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "UP")?
            {
                0
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "DOWN")?
            {
                1
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "END")?
            {
                2
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "HOME")?
            {
                3
            } else if case_value
                == u.get(
                    u.class("scaleform.clik.constants.NavigationCode")?,
                    "PAGE_UP",
                )?
            {
                4
            } else if case_value
                == u.get(
                    u.class("scaleform.clik.constants.NavigationCode")?,
                    "PAGE_DOWN",
                )?
            {
                5
            } else {
                6
            };
            if choice == 0 {
                if u.equals(u.get(this, "selectedIndex")?, Number(-1.0)) {
                    if u.truth(key_press) {
                        u.set(
                            this,
                            "selectedIndex",
                            Number(
                                (u.number(u.plus(
                                    u.get(this, "scrollPosition")?,
                                    u.get(this, "_totalRenderers")?,
                                ))) - (1.0),
                            ),
                        )?;
                    }
                } else if u.compare(
                    u.get(this, "_selectedIndex")?,
                    Number(0.0),
                    Comparison::Greater,
                ) {
                    if u.truth(key_press) {
                        u.set(
                            this,
                            "selectedIndex",
                            Number((u.number(u.get(this, "selectedIndex")?)) - 1.0),
                        )?;
                    }
                } else {
                    if u.equals(u.get(this, "wrapping")?, u.text("stick")) {
                    } else if u.equals(u.get(this, "wrapping")?, u.text("wrap")) {
                        if u.truth(key_press) {
                            u.set(
                                this,
                                "selectedIndex",
                                Number(
                                    (u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0),
                                ),
                            )?;
                        }
                    } else {
                        return Ok(Undefined);
                    }
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.equals(u.get(this, "_selectedIndex")?, Number(-1.0)) {
                    if u.truth(key_press) {
                        u.set(this, "selectedIndex", u.get(this, "_scrollPosition")?)?;
                    }
                } else if u.compare(
                    u.get(this, "_selectedIndex")?,
                    Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    Comparison::Less,
                ) {
                    if u.truth(key_press) {
                        u.set(
                            this,
                            "selectedIndex",
                            Number((u.number(u.get(this, "selectedIndex")?)) + 1.0),
                        )?;
                    }
                } else {
                    if u.equals(u.get(this, "wrapping")?, u.text("stick")) {
                    } else if u.equals(u.get(this, "wrapping")?, u.text("wrap")) {
                        if u.truth(key_press) {
                            u.set(this, "selectedIndex", Number(0.0))?;
                        }
                    } else {
                        return Ok(Undefined);
                    }
                }
                break 'choice1;
            }
            if choice <= 2 {
                if !(u.truth(key_press)) {
                    u.set(
                        this,
                        "selectedIndex",
                        Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    )?;
                }
                break 'choice1;
            }
            if choice <= 3 {
                if !(u.truth(key_press)) {
                    u.set(this, "selectedIndex", Number(0.0))?;
                }
                break 'choice1;
            }
            if choice <= 4 {
                if u.truth(key_press) {
                    u.set(
                        this,
                        "selectedIndex",
                        u.send(
                            u.class("Math")?,
                            "max",
                            &[
                                Number(0.0),
                                Number(
                                    (u.number(u.get(this, "_selectedIndex")?))
                                        - (u.number(u.get(this, "_totalRenderers")?)),
                                ),
                            ],
                        )?,
                    )?;
                }
                break 'choice1;
            }
            if choice <= 5 {
                if u.truth(key_press) {
                    u.set(
                        this,
                        "selectedIndex",
                        u.send(
                            u.class("Math")?,
                            "min",
                            &[
                                Number(
                                    (u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0),
                                ),
                                u.plus(
                                    u.get(this, "_selectedIndex")?,
                                    u.get(this, "_totalRenderers")?,
                                ),
                            ],
                        )?,
                    )?;
                }
                break 'choice1;
            }
            if choice <= 6 {
                return Ok(Undefined);
            }
        }
        u.set(event, "handled", Flag(true))?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK ScrollingList "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.CoreList", "configUI", &[])?;
        if u.get(this, "padding")?.missing() {
            u.set(
                this,
                "padding",
                u.construct(u.class("scaleform.clik.utils.Padding")?, &[])?,
            )?;
        }
        if (u.get(this, "_itemRenderer")?.missing())
            && (!(u.truth(u.get(this, "_usingExternalRenderers")?)))
        {
            u.set(this, "itemRendererName", u.get(this, "_itemRendererName")?)?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("scrollBar")])?) {
            u.send(this, "createScrollBar", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("renderers")])?) {
            u.set(this, "_autoRowHeight", Number(f64::NAN))?;
        }
        u.base_send(this, "scaleform.clik.controls.CoreList", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateScrollBar", &[])?;
        }
        Ok(Undefined)
    }

    fn draw_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let l = Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?) as u32
        ));
        let h = Number(u.number(u.get(this, "rowHeight")?));
        let w = Number(
            (u.number(u.get(this, "availableWidth")?))
                - (u.number(u.path(this, &["padding", "horizontal"])?)),
        );
        let rx =
            Number(u.number(u.plus(u.get(this, "margin")?, u.path(this, &["padding", "left"])?)));
        let ry =
            Number(u.number(u.plus(u.get(this, "margin")?, u.path(this, &["padding", "top"])?)));
        let data_will_change = Flag(u.truth(u.send(this, "isInvalid", &[u.text("data")])?));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            u.set(renderer, "x", rx)?;
            u.set(
                renderer,
                "y",
                u.plus(ry, Number((u.number(i)) * (u.number(h)))),
            )?;
            u.set(renderer, "width", w)?;
            u.set(renderer, "height", h)?;
            if !(u.truth(data_will_change)) {
                u.send(renderer, "validateNow", &[])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(this, "drawScrollBar", &[])?;
        Ok(Undefined)
    }

    fn create_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut sb = Null;
        let class_ref: Value;
        let sb_inst: Value;
        if u.truth(u.get(this, "_scrollBar")?) {
            u.send(
                u.get(this, "_scrollBar")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "SCROLL")?,
                    u.get(this, "handleScroll")?,
                    Flag(false),
                ],
            )?;
            u.send(
                u.get(this, "_scrollBar")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "handleScroll")?,
                    Flag(false),
                ],
            )?;
            u.set(u.get(this, "_scrollBar")?, "focusTarget", Null)?;
            if u.truth(u.send(
                u.get(this, "container")?,
                "contains",
                &[u.cast(u.get(this, "_scrollBar")?, u.class("DisplayObject")?)],
            )?) {
                u.send(
                    u.get(this, "container")?,
                    "removeChild",
                    &[u.cast(u.get(this, "_scrollBar")?, u.class("DisplayObject")?)],
                )?;
            }
            u.set(this, "_scrollBar", Null)?;
        }
        if (!(u.truth(u.get(this, "_scrollBarValue")?)))
            || (u.equals(u.get(this, "_scrollBarValue")?, u.text("")))
        {
            return Ok(Undefined);
        }
        u.set(this, "_autoScrollBar", Flag(false))?;
        if u.is(u.get(this, "_scrollBarValue")?, u.class("String")?) {
            if !u.get(this, "parent")?.missing() {
                sb = u.cast(
                    u.send(
                        u.get(this, "parent")?,
                        "getChildByName",
                        &[u.send(u.get(this, "_scrollBarValue")?, "toString", &[])?],
                    )?,
                    u.class("scaleform.clik.interfaces.IScrollBar")?,
                );
            }
            if sb.missing() {
                class_ref = u.cast(
                    u.builtin(
                        Builtin::Definition,
                        &[u.send(u.get(this, "_scrollBarValue")?, "toString", &[])?],
                    )?,
                    u.class("Class")?,
                );
                if u.truth(class_ref) {
                    sb = u.cast(
                        u.construct(class_ref, &[])?,
                        u.class("scaleform.clik.interfaces.IScrollBar")?,
                    );
                }
                if u.truth(sb) {
                    u.set(this, "_autoScrollBar", Flag(true))?;
                    sb_inst = u.cast(sb, u.class("Object")?);
                    if (u.truth(sb_inst)) && (u.truth(u.get(this, "thumbOffset")?)) {
                        u.set(sb_inst, "offsetTop", u.path(this, &["thumbOffset", "top"])?)?;
                        u.set(
                            sb_inst,
                            "offsetBottom",
                            u.path(this, &["thumbOffset", "bottom"])?,
                        )?;
                    }
                    u.send(
                        sb,
                        "addEventListener",
                        &[
                            u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                            u.get(this, "blockMouseWheel")?,
                            Flag(false),
                            Number(0.0),
                            Flag(true),
                        ],
                    )?;
                    u.send(
                        u.get(this, "container")?,
                        "addChild",
                        &[u.cast(sb, u.class("DisplayObject")?)],
                    )?;
                }
            }
        } else if u.is(u.get(this, "_scrollBarValue")?, u.class("Class")?) {
            sb = u.cast(
                u.construct(
                    u.cast(u.get(this, "_scrollBarValue")?, u.class("Class")?),
                    &[],
                )?,
                u.class("scaleform.clik.interfaces.IScrollBar")?,
            );
            u.send(
                sb,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                    u.get(this, "blockMouseWheel")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            if !sb.missing() {
                u.set(this, "_autoScrollBar", Flag(true))?;
                u.set(
                    u.cast(sb, u.class("Object")?),
                    "offsetTop",
                    u.path(this, &["thumbOffset", "top"])?,
                )?;
                u.set(
                    u.cast(sb, u.class("Object")?),
                    "offsetBottom",
                    u.path(this, &["thumbOffset", "bottom"])?,
                )?;
                u.send(
                    u.get(this, "container")?,
                    "addChild",
                    &[u.cast(sb, u.class("DisplayObject")?)],
                )?;
            }
        } else {
            sb = u.cast(
                u.get(this, "_scrollBarValue")?,
                u.class("scaleform.clik.interfaces.IScrollBar")?,
            );
        }
        u.set(this, "_scrollBar", sb)?;
        u.send(this, "invalidateSize", &[])?;
        if u.get(this, "_scrollBar")?.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_scrollBar")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "SCROLL")?,
                u.get(this, "handleScroll")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "_scrollBar")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "handleScroll")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(u.get(this, "_scrollBar")?, "focusTarget", this)?;
        u.set(u.get(this, "_scrollBar")?, "tabEnabled", Flag(false))?;
        Ok(Undefined)
    }

    fn draw_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_autoScrollBar")?)) {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "_scrollBar")?,
            "x",
            Number(
                ((u.number(u.get(this, "_width")?))
                    - (u.number(u.path(this, &["_scrollBar", "width"])?)))
                    - (u.number(u.get(this, "margin")?)),
            ),
        )?;
        u.set(u.get(this, "_scrollBar")?, "y", u.get(this, "margin")?)?;
        u.set(
            u.get(this, "_scrollBar")?,
            "height",
            u.get(this, "availableHeight")?,
        )?;
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn update_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scroll_indicator: Value;
        if u.get(this, "_scrollBar")?.missing() {
            return Ok(Undefined);
        }
        _ = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                Number(
                    (u.number(u.path(this, &["_dataProvider", "length"])?))
                        - (u.number(u.get(this, "_totalRenderers")?)),
                ),
            ],
        )?));
        if u.is(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        ) {
            scroll_indicator = u.cast(
                u.get(this, "_scrollBar")?,
                u.class("scaleform.clik.controls.ScrollIndicator")?,
            );
            u.send(
                scroll_indicator,
                "setScrollProperties",
                &[
                    Number(
                        (u.number(u.path(this, &["_dataProvider", "length"])?))
                            - (u.number(u.get(this, "_totalRenderers")?)),
                    ),
                    Number(0.0),
                    Number(
                        (u.number(u.path(this, &["_dataProvider", "length"])?))
                            - (u.number(u.get(this, "_totalRenderers")?)),
                    ),
                ],
            )?;
        }
        u.set(
            u.get(this, "_scrollBar")?,
            "position",
            u.get(this, "_scrollPosition")?,
        )?;
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.CoreList", "changeFocus", &[])?;
        let renderer = u.send(
            this,
            "getRendererAt",
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "_scrollPosition")?,
            ],
        )?;
        if !renderer.missing() {
            u.set(
                renderer,
                "displayFocus",
                Flag(u.compare(u.get(this, "focused")?, Number(0.0), Comparison::Greater)),
            )?;
            u.send(renderer, "validateNow", &[])?;
        }
        Ok(Undefined)
    }

    fn refresh_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_scrollPosition",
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
                                (u.number(u.path(this, &["_dataProvider", "length"])?))
                                    - (u.number(u.get(this, "_totalRenderers")?)),
                            ),
                        ],
                    )?,
                    u.get(this, "_scrollPosition")?,
                ],
            )?,
        )?;
        u.set(
            this,
            "selectedIndex",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    u.get(this, "_selectedIndex")?,
                ],
            )?,
        )?;
        u.send(this, "updateSelectedIndex", &[])?;
        u.send(
            u.get(this, "_dataProvider")?,
            "requestItemRange",
            &[
                u.get(this, "_scrollPosition")?,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                        Number(
                            (u.number(u.plus(
                                u.get(this, "_scrollPosition")?,
                                u.get(this, "_totalRenderers")?,
                            ))) - (1.0),
                        ),
                    ],
                )?,
                u.get(this, "populateData")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn update_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(
            u.get(this, "_selectedIndex")?,
            u.get(this, "_newSelectedIndex")?,
        ) {
            return Ok(Undefined);
        }
        if u.equals(u.get(this, "_totalRenderers")?, Number(0.0)) {
            return Ok(Undefined);
        }
        let mut renderer = u.send(
            this,
            "getRendererAt",
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "scrollPosition")?,
            ],
        )?;
        if !renderer.missing() {
            u.set(renderer, "selected", Flag(false))?;
            u.send(renderer, "validateNow", &[])?;
        }
        u.base_set(
            this,
            "scaleform.clik.controls.CoreList",
            "selectedIndex",
            u.get(this, "_newSelectedIndex")?,
        )?;
        if (u.compare(
            u.get(this, "_selectedIndex")?,
            Number(0.0),
            Comparison::Less,
        )) || (u.compare(
            u.get(this, "_selectedIndex")?,
            u.path(this, &["_dataProvider", "length"])?,
            Comparison::GreaterEqual,
        )) {
            return Ok(Undefined);
        }
        renderer = u.send(
            this,
            "getRendererAt",
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "_scrollPosition")?,
            ],
        )?;
        if !renderer.missing() {
            u.set(renderer, "selected", Flag(true))?;
            u.send(renderer, "validateNow", &[])?;
        } else {
            u.send(this, "scrollToIndex", &[u.get(this, "_selectedIndex")?])?;
            renderer = u.send(
                this,
                "getRendererAt",
                &[
                    u.get(this, "_selectedIndex")?,
                    u.get(this, "scrollPosition")?,
                ],
            )?;
            u.set(renderer, "selected", Flag(true))?;
            u.send(renderer, "validateNow", &[])?;
        }
        Ok(Undefined)
    }

    fn calculate_renderer_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer: Value;
        if (u.truth(u.builtin(Builtin::IsNan, &[u.get(this, "_rowHeight")?])?))
            && (u.truth(u.builtin(Builtin::IsNan, &[u.get(this, "_autoRowHeight")?])?))
        {
            renderer = u.send(this, "createRenderer", &[Number(0.0)])?;
            u.set(this, "_autoRowHeight", u.get(renderer, "height")?)?;
            u.send(this, "cleanUpRenderer", &[renderer])?;
        }
        Ok(Number(f64::from(
            u.int(Number(f64::from(
                (u.int(Number(
                    ((u.number(u.get(this, "availableHeight")?))
                        - (u.number(u.path(this, &["padding", "vertical"])?)))
                        / (u.number(u.get(this, "rowHeight")?)),
                )))
                .wrapping_shr(0_i32 as u32),
            ))) as u32,
        )))
    }

    fn handle_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "scrollPosition",
            u.path(this, &["_scrollBar", "position"])?,
        )?;
        Ok(Undefined)
    }

    fn populate_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);

        let mut renderer: Value;
        let mut index: Value;
        let mut list_data: Value;
        let dl = Number(f64::from(u.int(u.get(data, "length")?) as u32));
        let l = Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?) as u32
        ));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            index = Number(f64::from(
                u.int(u.plus(u.get(this, "_scrollPosition")?, i)) as u32
            ));
            list_data = u.construct(
                u.class("scaleform.clik.data.ListData")?,
                &[
                    index,
                    u.send(this, "itemToLabel", &[u.at(data, i)?])?,
                    Flag(u.equals(u.get(this, "_selectedIndex")?, index)),
                ],
            )?;
            u.set(
                renderer,
                "enabled",
                if u.compare(i, dl, Comparison::GreaterEqual) {
                    Flag(false)
                } else {
                    Flag(true)
                },
            )?;
            u.send(renderer, "setListData", &[list_data])?;
            u.send(renderer, "setData", &[u.at(data, i)?])?;
            u.send(renderer, "validateNow", &[])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn scroll_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let delta = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(
            this,
            "scrollPosition",
            Number((u.number(u.get(this, "scrollPosition")?)) - (u.number(delta))),
        )?;
        Ok(Undefined)
    }

    fn block_mouse_wheel(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(event, "stopPropagation", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "wrapping", u.text("normal"))?;
        u.set(this, "thumbSizeFactor", Number(1.0))?;
        u.set(this, "_margin", Number(0.0))?;
        u.base_init(this, "scaleform.clik.controls.CoreList", &[])?;
        Ok(Undefined)
    }
}

pub mod slider {
    use super::*;
    pub const SLIDER: Panel = Panel {
        name: "scaleform.clik.controls.Slider",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("liveDragging", Kind::Boolean),
            Field("state", Kind::String),
            Field("offsetLeft", Kind::Number),
            Field("offsetRight", Kind::Number),
            Field("_minimum", Kind::Number),
            Field("_maximum", Kind::Number),
            Field("_value", Kind::Number),
            Field("_snapInterval", Kind::Number),
            Field("_snapping", Kind::Boolean),
            Field("_dragOffset", Kind::Reference),
            Field("_trackDragMouseIndex", Kind::Number),
            Field("_trackPressed", Kind::Boolean),
            Field("_thumbPressed", Kind::Boolean),
            Field("thumb", Kind::Reference),
            Field("track", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("value", get_value),
            Write("value", set_value),
            Read("maximum", get_maximum),
            Write("maximum", set_maximum),
            Read("minimum", get_minimum),
            Write("minimum", set_minimum),
            Read("position", get_position),
            Write("position", set_position),
            Read("snapping", get_snapping),
            Write("snapping", set_snapping),
            Read("snapInterval", get_snap_interval),
            Write("snapInterval", set_snap_interval),
            Method("invalidateSettings", invalidate_settings),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("updateThumb", update_thumb),
            Method("beginDrag", begin_drag),
            Method("doDrag", do_drag),
            Method("endDrag", end_drag),
            Method("trackPress", track_press),
            Method("lockValue", lock_value),
            Method("scrollWheel", scroll_wheel),
        ],
        start: None,
        create: Some(build),
    };

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "constraints",
            u.construct(
                u.class("scaleform.clik.utils.Constraints")?,
                &[this, u.text("reflow")],
            )?,
        )?;
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        u.set(this, "tabChildren", Flag(false))?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", u.get(this, "enabled")?)?,
        )?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(
            value,
            u.base_get(this, "scaleform.clik.core.UIComponent", "enabled")?,
        ) {
            return Ok(Undefined);
        }
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.set(
            u.get(this, "thumb")?,
            "enabled",
            u.set(u.get(this, "track")?, "enabled", value)?,
        )?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "focusable", value)?;
        u.set(this, "tabChildren", Flag(false))?;
        Ok(Undefined)
    }

    fn get_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_value")?)))
    }

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_value", u.send(this, "lockValue", &[value])?)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.SliderEvent")?,
                &[
                    u.text("valueChange"),
                    Flag(false),
                    Flag(true),
                    u.get(this, "_value")?,
                ],
            )?],
        )?;
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn get_maximum(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_maximum")?)))
    }

    fn set_maximum(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_maximum", value)?;
        Ok(Undefined)
    }

    fn get_minimum(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_minimum")?)))
    }

    fn set_minimum(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_minimum", value)?;
        Ok(Undefined)
    }

    fn get_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_value")?)))
    }

    fn set_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_value", value)?;
        Ok(Undefined)
    }

    fn get_snapping(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_snapping")?)))
    }

    fn set_snapping(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_snapping", value)?;
        u.send(this, "invalidateSettings", &[])?;
        Ok(Undefined)
    }

    fn get_snap_interval(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_snapInterval")?)))
    }

    fn set_snap_interval(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_snapInterval", value)?;
        u.send(this, "invalidateSettings", &[])?;
        Ok(Undefined)
    }

    fn invalidate_settings(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("settings")])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        let key_press = Flag(u.truth({
            let test = Flag(u.equals(u.get(details, "value")?, u.text("keyDown")));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(details, "value")?, u.text("keyHold")))
            }
        }));
        'choice1: {
            let case_value = u.get(details, "navEquivalent")?;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?
            {
                0
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?
            {
                1
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "HOME")?
            {
                2
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "END")?
            {
                3
            } else {
                4
            };
            if choice == 0 {
                if u.truth(key_press) {
                    u.set(
                        this,
                        "value",
                        u.plus(u.get(this, "value")?, u.get(this, "_snapInterval")?),
                    )?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.truth(key_press) {
                    u.set(
                        this,
                        "value",
                        Number(
                            (u.number(u.get(this, "value")?))
                                - (u.number(u.get(this, "_snapInterval")?)),
                        ),
                    )?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 2 {
                if !(u.truth(key_press)) {
                    u.set(this, "value", u.get(this, "minimum")?)?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 3 {
                if !(u.truth(key_press)) {
                    u.set(this, "value", u.get(this, "maximum")?)?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 4 {
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK Slider "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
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
            u.get(this, "thumb")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "beginDrag")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "track")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "trackPress")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(this, "tabEnabled", Flag(true))?;
        u.set(
            u.get(this, "thumb")?,
            "focusTarget",
            u.set(u.get(this, "track")?, "focusTarget", this)?,
        )?;
        u.set(
            u.get(this, "thumb")?,
            "enabled",
            u.set(u.get(this, "track")?, "enabled", u.get(this, "enabled")?)?,
        )?;
        u.set(u.get(this, "thumb")?, "lockDragStateChange", Flag(true))?;
        u.send(
            u.get(this, "constraints")?,
            "addElement",
            &[
                u.text("track"),
                u.get(this, "track")?,
                Number(f64::from(1_i32 | 2_i32)),
            ],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let lst_x: Value;
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            u.send(
                this,
                "gotoAndPlay",
                &[if !(u.truth(u.get(this, "enabled")?)) {
                    u.text("disabled")
                } else {
                    if u.truth(u.get(this, "_focused")?) {
                        u.text("focused")
                    } else {
                        u.text("default")
                    }
                }],
            )?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            lst_x = Number(u.number(u.path(this, &["thumb", "x"])?));
            u.set(
                u.get(this, "thumb")?,
                "x",
                u.path(this, &["thumb", "width"])?,
            )?;
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "update",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            u.set(u.get(this, "thumb")?, "x", lst_x)?;
        }
        u.send(this, "updateThumb", &[])?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "changeFocus", &[])?;
        u.send(this, "invalidateState", &[])?;
        if u.truth(u.get(this, "enabled")?) {
            if !(u.truth(u.get(this, "_thumbPressed")?)) {
                u.set(
                    u.get(this, "thumb")?,
                    "displayFocus",
                    Flag(!u.equals(u.get(this, "_focused")?, Number(0.0))),
                )?;
            }
            if !(u.truth(u.get(this, "_trackPressed")?)) {
                u.set(
                    u.get(this, "track")?,
                    "displayFocus",
                    Flag(!u.equals(u.get(this, "_focused")?, Number(0.0))),
                )?;
            }
        }
        Ok(Undefined)
    }

    fn update_thumb(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        let track_width = Number(
            ((u.number(u.get(this, "_width")?)) - (u.number(u.get(this, "offsetLeft")?)))
                - (u.number(u.get(this, "offsetRight")?)),
        );
        u.set(
            u.get(this, "thumb")?,
            "x",
            u.plus(
                Number(
                    ((((u.number(u.get(this, "_value")?)) - (u.number(u.get(this, "_minimum")?)))
                        / ((u.number(u.get(this, "_maximum")?))
                            - (u.number(u.get(this, "_minimum")?))))
                        * (u.number(track_width)))
                        - ((u.number(u.path(this, &["thumb", "width"])?)) / (2.0)),
                ),
                u.get(this, "offsetLeft")?,
            ),
        )?;
        Ok(Undefined)
    }

    fn begin_drag(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        u.set(this, "_thumbPressed", Flag(true))?;
        let lp = u.send(
            this,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[u.get(e, "stageX")?, u.get(e, "stageY")?],
            )?],
        )?;
        u.set(
            this,
            "_dragOffset",
            u.record(&[(
                "x",
                Number(
                    ((u.number(u.get(lp, "x")?)) - (u.number(u.path(this, &["thumb", "x"])?)))
                        - ((u.number(u.path(this, &["thumb", "width"])?)) / (2.0)),
                ),
            )]),
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "doDrag")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "endDrag")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn do_drag(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let lp = u.send(
            this,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[u.get(e, "stageX")?, u.get(e, "stageY")?],
            )?],
        )?;
        let thumb_position =
            Number((u.number(u.get(lp, "x")?)) - (u.number(u.path(this, &["_dragOffset", "x"])?)));
        let track_width = Number(
            ((u.number(u.get(this, "_width")?)) - (u.number(u.get(this, "offsetLeft")?)))
                - (u.number(u.get(this, "offsetRight")?)),
        );
        let new_value = Number(u.number(u.send(
            this,
            "lockValue",
            &[u.plus(
                Number(
                    (((u.number(thumb_position)) - (u.number(u.get(this, "offsetLeft")?)))
                        / (u.number(track_width)))
                        * ((u.number(u.get(this, "_maximum")?))
                            - (u.number(u.get(this, "_minimum")?))),
                ),
                u.get(this, "_minimum")?,
            )],
        )?));
        if u.equals(u.get(this, "value")?, new_value) {
            return Ok(Undefined);
        }
        u.set(this, "_value", new_value)?;
        u.send(this, "updateThumb", &[])?;
        if u.truth(u.get(this, "liveDragging")?) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.SliderEvent")?,
                    &[
                        u.text("valueChange"),
                        Flag(false),
                        Flag(true),
                        u.get(this, "_value")?,
                    ],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn end_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "doDrag")?,
                Flag(false),
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "endDrag")?,
                Flag(false),
            ],
        )?;
        if !(u.truth(u.get(this, "liveDragging")?)) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.SliderEvent")?,
                    &[
                        u.text("valueChange"),
                        Flag(false),
                        Flag(true),
                        u.get(this, "_value")?,
                    ],
                )?],
            )?;
        }
        u.set(this, "_trackDragMouseIndex", Undefined)?;
        u.set(this, "_thumbPressed", Flag(false))?;
        u.set(this, "_trackPressed", Flag(false))?;
        Ok(Undefined)
    }

    fn track_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        u.set(this, "_trackPressed", Flag(true))?;
        u.set(u.get(this, "track")?, "focused", u.get(this, "_focused")?)?;
        let track_width = Number(
            ((u.number(u.get(this, "_width")?)) - (u.number(u.get(this, "offsetLeft")?)))
                - (u.number(u.get(this, "offsetRight")?)),
        );
        let new_value = Number(u.number(u.send(
            this,
            "lockValue",
            &[u.plus(
                Number(
                    ((((u.number(u.get(e, "localX")?)) * (u.number(u.get(this, "scaleX")?)))
                        - (u.number(u.get(this, "offsetLeft")?)))
                        / (u.number(track_width)))
                        * ((u.number(u.get(this, "_maximum")?))
                            - (u.number(u.get(this, "_minimum")?))),
                ),
                u.get(this, "_minimum")?,
            )],
        )?));
        if u.equals(u.get(this, "value")?, new_value) {
            return Ok(Undefined);
        }
        u.set(this, "value", new_value)?;
        if !(u.truth(u.get(this, "liveDragging")?)) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.SliderEvent")?,
                    &[
                        u.text("valueChange"),
                        Flag(false),
                        Flag(true),
                        u.get(this, "_value")?,
                    ],
                )?],
            )?;
        }
        u.set(this, "_trackDragMouseIndex", Number(0.0))?;
        u.set(this, "_dragOffset", u.record(&[("x", Number(0.0))]))?;
        Ok(Undefined)
    }

    fn lock_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut lvalue = Number(u.number(Value::arg(args, 0)));

        lvalue = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                u.get(this, "_minimum")?,
                u.send(u.class("Math")?, "min", &[u.get(this, "_maximum")?, lvalue])?,
            ],
        )?));
        if !(u.truth(u.get(this, "snapping")?)) {
            return Ok(Number(u.number(lvalue)));
        }
        let result = Number(
            (u.number(u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (u.number(lvalue)) / (u.number(u.get(this, "snapInterval")?)),
                )],
            )?)) * (u.number(u.get(this, "snapInterval")?)),
        );
        Ok(Number(u.number(result)))
    }

    fn scroll_wheel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let delta = Number(u.number(Value::arg(args, 0)));
        if u.truth(u.get(this, "_focused")?) {
            u.set(
                this,
                "value",
                Number(
                    (u.number(u.get(this, "value")?))
                        - ((u.number(delta)) * (u.number(u.get(this, "_snapInterval")?))),
                ),
            )?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "liveDragging", Flag(true))?;
        u.set(this, "state", u.text("default"))?;
        u.set(this, "offsetLeft", Number(0.0))?;
        u.set(this, "offsetRight", Number(0.0))?;
        u.set(this, "_minimum", Number(0.0))?;
        u.set(this, "_maximum", Number(10.0))?;
        u.set(this, "_value", Number(0.0))?;
        u.set(this, "_snapInterval", Number(1.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod status_indicator {
    use super::*;
    pub const STATUS_INDICATOR: Panel = Panel {
        name: "scaleform.clik.controls.StatusIndicator",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_maximum", Kind::Number),
            Field("_minimum", Kind::Number),
            Field("_value", Kind::Number),
            Method("initialize", initialize),
            Read("maximum", get_maximum),
            Write("maximum", set_maximum),
            Read("minimum", get_minimum),
            Write("minimum", set_minimum),
            Read("value", get_value),
            Write("value", set_value),
            Read("position", get_position),
            Write("position", set_position),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("updatePosition", update_position),
        ],
        start: None,
        create: Some(build),
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_maximum(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_maximum")?)))
    }

    fn set_maximum(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_maximum", value)?;
        Ok(Undefined)
    }

    fn get_minimum(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_minimum")?)))
    }

    fn set_minimum(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "_minimum")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_minimum", value)?;
        u.send(this, "updatePosition", &[])?;
        Ok(Undefined)
    }

    fn get_value(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_value")?)))
    }

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let range = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                u.get(this, "_minimum")?,
                u.send(u.class("Math")?, "min", &[u.get(this, "_maximum")?, value])?,
            ],
        )?));
        if u.equals(u.get(this, "_value")?, range) {
            return Ok(Undefined);
        }
        u.set(this, "_value", range)?;
        u.send(this, "updatePosition", &[])?;
        Ok(Undefined)
    }

    fn get_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_value")?)))
    }

    fn set_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "value", value)?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK StatusIndicator "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(this, "tabEnabled", u.set(this, "focusable", Flag(false))?)?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updatePosition", &[])?;
        }
        Ok(Undefined)
    }

    fn update_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "enabled")?)) {
            return Ok(Undefined);
        }
        let percent = Number(
            ((u.number(u.get(this, "_value")?)) - (u.number(u.get(this, "_minimum")?)))
                / ((u.number(u.get(this, "_maximum")?)) - (u.number(u.get(this, "_minimum")?))),
        );
        u.send(
            this,
            "gotoAndStop",
            &[u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(1.0),
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            (u.number(percent)) * (u.number(u.get(this, "totalFrames")?)),
                        )],
                    )?,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_maximum", Number(10.0))?;
        u.set(this, "_minimum", Number(0.0))?;
        u.set(this, "_value", Number(0.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod text_area {
    use super::*;
    pub const TEXT_AREA: Panel = Panel {
        name: "scaleform.clik.controls.TextArea",
        base: "scaleform.clik.controls.TextInput",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_scrollPolicy", Kind::String),
            Field("_position", Kind::Int),
            Field("_maxScroll", Kind::Number),
            Field("_resetScrollPosition", Kind::Boolean),
            Field("_scrollBarValue", Kind::Reference),
            Field("_autoScrollBar", Kind::Boolean),
            Field("_thumbOffset", Kind::Reference),
            Field("_minThumbSize", Kind::Uint),
            Field("_scrollBar", Kind::Reference),
            Field("container", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("position", get_position),
            Write("position", set_position),
            Read("scrollBar", get_scroll_bar),
            Write("scrollBar", set_scroll_bar),
            Read("minThumbSize", get_min_thumb_size),
            Write("minThumbSize", set_min_thumb_size),
            Read("thumbOffset", get_thumb_offset),
            Write("thumbOffset", set_thumb_offset),
            Read("availableWidth", get_available_width),
            Read("availableHeight", get_available_height),
            Method("toString", to_string),
            Method("handleInput", handle_input),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("createScrollBar", create_scroll_bar),
            Method("drawScrollBar", draw_scroll_bar),
            Method("updateScrollBar", update_scroll_bar),
            Method("updateText", update_text),
            Method("updateTextField", update_text_field),
            Method("handleScroll", handle_scroll),
            Method("blockMouseWheel", block_mouse_wheel),
            Method("handleTextChange", handle_text_change),
            Method("onScroller", on_scroller),
        ],
        start: None,
        create: Some(build),
    };

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.set(
                this,
                "constraints",
                u.construct(
                    u.class("scaleform.clik.utils.Constraints")?,
                    &[this, u.text("counterScale")],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.TextInput", "initialize", &[])?;
        if u.get(this, "container")?.missing() {
            u.set(this, "container", u.construct(u.class("Sprite")?, &[])?)?;
            u.send(this, "addChild", &[u.get(this, "container")?])?;
        }
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.controls.TextInput",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.TextInput", "enabled", value)?;
        u.send(this, "updateScrollBar", &[])?;
        Ok(Undefined)
    }

    fn get_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_position")?))))
    }

    fn set_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "_position", value)?;
        u.set(
            u.get(this, "textField")?,
            "scrollV",
            u.get(this, "_position")?,
        )?;
        Ok(Undefined)
    }

    fn get_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_scrollBar")
    }

    fn set_scroll_bar(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_scrollBarValue", value)?;
        u.send(this, "invalidate", &[u.text("scrollBar")])?;
        Ok(Undefined)
    }

    fn get_min_thumb_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.get(this, "_minThumbSize")?) as u32
        )))
    }

    fn set_min_thumb_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        u.set(this, "_minThumbSize", value)?;
        if !(u.truth(u.get(this, "_autoScrollBar")?)) {
            return Ok(Undefined);
        }
        let indicator = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        );
        u.set(indicator, "minThumbSize", value)?;
        Ok(Undefined)
    }

    fn get_thumb_offset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_thumbOffset")
    }

    fn set_thumb_offset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        u.set(this, "_thumbOffset", value)?;
        if !(u.truth(u.get(this, "_autoScrollBar")?)) {
            return Ok(Undefined);
        }
        let indicator = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        );
        u.set(
            indicator,
            "offsetTop",
            u.path(this, &["_thumbOffset", "top"])?,
        )?;
        u.set(
            indicator,
            "offsetBottom",
            u.path(this, &["_thumbOffset", "bottom"])?,
        )?;
        Ok(Undefined)
    }

    fn get_available_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.send(u.class("Math")?, "round", &[u.get(this, "_width")?])?))
                - (u.number(
                    if (u.truth(u.get(this, "_autoScrollBar")?))
                        && (u.truth(u.get(
                            u.cast(u.get(this, "_scrollBar")?, u.class("MovieClip")?),
                            "visible",
                        )?))
                    {
                        u.send(
                            u.class("Math")?,
                            "round",
                            &[u.path(this, &["_scrollBar", "width"])?],
                        )?
                    } else {
                        Number(0.0)
                    },
                )),
        ))
    }

    fn get_available_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[u.get(this, "_height")?],
        )?)))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK TextArea "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let page_lines: Value;
        let page_lines_down: Value;
        u.base_send(
            this,
            "scaleform.clik.controls.TextInput",
            "handleInput",
            &[event],
        )?;
        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_editable")?) {
            return Ok(Undefined);
        }
        let nav_code = u.coerce(u.path(event, &["details", "navEquivalent"])?, Kind::String);
        if u.equals(u.path(event, &["details", "value"])?, u.text("keyDown")) {
            return Ok(Undefined);
        }
        'choice1: {
            let case_value = nav_code;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "UP")?
            {
                0
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "DOWN")?
            {
                1
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "END")?
            {
                2
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "HOME")?
            {
                3
            } else if case_value
                == u.get(
                    u.class("scaleform.clik.constants.NavigationCode")?,
                    "PAGE_UP",
                )?
            {
                4
            } else if case_value
                == u.get(
                    u.class("scaleform.clik.constants.NavigationCode")?,
                    "PAGE_DOWN",
                )?
            {
                5
            } else {
                6
            };
            if choice == 0 {
                if u.equals(u.get(this, "position")?, Number(1.0)) {
                    return Ok(Undefined);
                }
                u.set(
                    this,
                    "position",
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(1.0),
                            Number((u.number(u.get(this, "position")?)) - (1.0)),
                        ],
                    )?,
                )?;
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
            if choice <= 1 {
                if u.equals(u.get(this, "position")?, u.get(this, "_maxScroll")?) {
                    return Ok(Undefined);
                }
                u.set(
                    this,
                    "position",
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.get(this, "_maxScroll")?,
                            u.plus(u.get(this, "position")?, Number(1.0)),
                        ],
                    )?,
                )?;
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
            if choice <= 2 {
                u.set(this, "position", u.get(this, "_maxScroll")?)?;
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
            if choice <= 3 {
                u.set(this, "position", Number(1.0))?;
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
            if choice <= 4 {
                page_lines = Number(
                    (u.number(u.path(this, &["textField", "bottomScrollV"])?))
                        - (u.number(u.path(this, &["textField", "scrollV"])?)),
                );
                u.set(
                    this,
                    "position",
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(1.0),
                            Number((u.number(u.get(this, "position")?)) - (u.number(page_lines))),
                        ],
                    )?,
                )?;
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
            if choice <= 5 {
                page_lines_down = Number(
                    (u.number(u.path(this, &["textField", "bottomScrollV"])?))
                        - (u.number(u.path(this, &["textField", "scrollV"])?)),
                );
                u.set(
                    this,
                    "position",
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.get(this, "_maxScroll")?,
                            u.plus(u.get(this, "position")?, page_lines_down),
                        ],
                    )?,
                )?;
                u.set(event, "handled", Flag(true))?;
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.TextInput", "configUI", &[])?;
        if !u.get(this, "textField")?.missing() {
            u.send(
                u.get(this, "textField")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "SCROLL")?,
                    u.get(this, "onScroller")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("scrollBar")])?) {
            u.send(this, "createScrollBar", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            if u.truth(u.get(this, "_newFrame")?) {
                u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
                u.set(this, "_newFrame", Null)?;
            }
            u.send(this, "updateAfterStateChange", &[])?;
            u.send(this, "updateTextField", &[])?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ComponentEvent")?,
                    &[u.text("stateChange")],
                )?],
            )?;
            u.send(this, "invalidate", &[u.text("size")])?;
        } else if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateText", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(this, "removeChild", &[u.get(this, "container")?])?;
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            u.set(
                u.get(this, "container")?,
                "scaleX",
                Number((1.0) / (u.number(u.get(this, "scaleX")?))),
            )?;
            u.set(
                u.get(this, "container")?,
                "scaleY",
                Number((1.0) / (u.number(u.get(this, "scaleY")?))),
            )?;
            if !(u.truth(u.get(this, "constraintsDisabled")?)) {
                u.send(
                    u.get(this, "constraints")?,
                    "update",
                    &[u.get(this, "availableWidth")?, u.get(this, "_height")?],
                )?;
                if !(u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "enabled")?)) {
                    _ = Number(f64::from(
                        u.int(u.path(this, &["textField", "textWidth"])?) as u32
                    ));
                }
            }
            u.send(this, "addChild", &[u.get(this, "container")?])?;
            if u.truth(u.get(this, "_autoScrollBar")?) {
                u.send(this, "drawScrollBar", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn create_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut sb = Null;
        let class_ref: Value;
        let sb_object: Value;
        if !u.get(this, "_scrollBar")?.missing() {
            u.send(
                u.get(this, "_scrollBar")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "SCROLL")?,
                    u.get(this, "handleScroll")?,
                    Flag(false),
                ],
            )?;
            u.send(
                u.get(this, "_scrollBar")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "handleScroll")?,
                    Flag(false),
                ],
            )?;
            u.set(u.get(this, "_scrollBar")?, "focusTarget", Null)?;
            if u.truth(u.send(
                u.get(this, "container")?,
                "contains",
                &[u.cast(u.get(this, "_scrollBar")?, u.class("DisplayObject")?)],
            )?) {
                u.send(
                    u.get(this, "container")?,
                    "removeChild",
                    &[u.cast(u.get(this, "_scrollBar")?, u.class("DisplayObject")?)],
                )?;
            }
            u.set(this, "_scrollBar", Null)?;
        }
        if (!(u.truth(u.get(this, "_scrollBarValue")?)))
            || (u.equals(u.get(this, "_scrollBarValue")?, u.text("")))
        {
            return Ok(Undefined);
        }
        u.set(this, "_autoScrollBar", Flag(false))?;
        if u.is(u.get(this, "_scrollBarValue")?, u.class("String")?) {
            if !u.get(this, "parent")?.missing() {
                sb = u.cast(
                    u.send(
                        u.get(this, "parent")?,
                        "getChildByName",
                        &[u.send(u.get(this, "_scrollBarValue")?, "toString", &[])?],
                    )?,
                    u.class("scaleform.clik.interfaces.IScrollBar")?,
                );
            }
            if sb.missing() {
                class_ref = u.cast(
                    u.builtin(
                        Builtin::Definition,
                        &[u.send(u.get(this, "_scrollBarValue")?, "toString", &[])?],
                    )?,
                    u.class("Class")?,
                );
                if u.truth(class_ref) {
                    sb = u.cast(
                        u.construct(class_ref, &[])?,
                        u.class("scaleform.clik.interfaces.IScrollBar")?,
                    );
                }
                if u.truth(sb) {
                    u.set(this, "_autoScrollBar", Flag(true))?;
                    sb_object = u.cast(sb, u.class("Object")?);
                    if (u.truth(sb_object)) && (u.truth(u.get(this, "_thumbOffset")?)) {
                        u.set(
                            sb_object,
                            "offsetTop",
                            u.path(this, &["_thumbOffset", "top"])?,
                        )?;
                        u.set(
                            sb_object,
                            "offsetBottom",
                            u.path(this, &["_thumbOffset", "bottom"])?,
                        )?;
                    }
                    u.send(
                        sb,
                        "addEventListener",
                        &[
                            u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                            u.get(this, "blockMouseWheel")?,
                            Flag(false),
                            Number(0.0),
                            Flag(true),
                        ],
                    )?;
                    u.set(
                        u.cast(sb, u.class("Object")?),
                        "minThumbSize",
                        u.get(this, "_minThumbSize")?,
                    )?;
                    u.send(
                        u.get(this, "container")?,
                        "addChild",
                        &[u.cast(sb, u.class("DisplayObject")?)],
                    )?;
                }
            }
        } else if u.is(u.get(this, "_scrollBarValue")?, u.class("Class")?) {
            sb = u.cast(
                u.construct(
                    u.cast(u.get(this, "_scrollBarValue")?, u.class("Class")?),
                    &[],
                )?,
                u.class("scaleform.clik.interfaces.IScrollBar")?,
            );
            u.send(
                sb,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                    u.get(this, "blockMouseWheel")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            if !sb.missing() {
                u.set(this, "_autoScrollBar", Flag(true))?;
                u.set(
                    u.cast(sb, u.class("Object")?),
                    "offsetTop",
                    u.path(this, &["_thumbOffset", "top"])?,
                )?;
                u.set(
                    u.cast(sb, u.class("Object")?),
                    "offsetBottom",
                    u.path(this, &["_thumbOffset", "bottom"])?,
                )?;
                u.set(
                    u.cast(sb, u.class("Object")?),
                    "minThumbSize",
                    u.get(this, "_minThumbSize")?,
                )?;
                u.send(
                    u.get(this, "container")?,
                    "addChild",
                    &[u.cast(sb, u.class("DisplayObject")?)],
                )?;
            }
        } else {
            sb = u.cast(
                u.get(this, "_scrollBarValue")?,
                u.class("scaleform.clik.interfaces.IScrollBar")?,
            );
        }
        u.set(this, "_scrollBar", sb)?;
        u.send(this, "invalidateSize", &[])?;
        if !u.get(this, "_scrollBar")?.missing() {
            u.send(
                u.get(this, "_scrollBar")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "SCROLL")?,
                    u.get(this, "handleScroll")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "_scrollBar")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "handleScroll")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.set(u.get(this, "_scrollBar")?, "focusTarget", this)?;
            u.set(
                u.cast(u.get(this, "_scrollBar")?, u.class("Object")?),
                "scrollTarget",
                u.get(this, "textField")?,
            )?;
            u.set(u.get(this, "_scrollBar")?, "tabEnabled", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn draw_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_autoScrollBar")?)) {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "_scrollBar")?,
            "x",
            Number(
                (u.number(u.get(this, "_width")?))
                    - (u.number(u.path(this, &["_scrollBar", "width"])?)),
            ),
        )?;
        u.set(
            u.get(this, "_scrollBar")?,
            "height",
            u.get(this, "availableHeight")?,
        )?;
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn update_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_maxScroll",
            u.path(this, &["textField", "maxScrollV"])?,
        )?;
        let indicator = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        );
        if indicator.missing() {
            return Ok(Undefined);
        }
        let text_element = u.send(
            u.get(this, "constraints")?,
            "getElement",
            &[u.text("textField")],
        )?;
        if (u.equals(u.get(this, "_scrollPolicy")?, u.text("on")))
            || ((u.equals(u.get(this, "_scrollPolicy")?, u.text("auto")))
                && (u.compare(
                    u.path(this, &["textField", "maxScrollV"])?,
                    Number(1.0),
                    Comparison::Greater,
                )))
        {
            if (u.truth(u.get(this, "_autoScrollBar")?))
                && (!(u.truth(u.get(indicator, "visible")?)))
            {
                if !text_element.missing() {
                    u.send(
                        u.get(this, "constraints")?,
                        "update",
                        &[u.get(this, "_width")?, u.get(this, "_height")?],
                    )?;
                    u.send(this, "invalidate", &[])?;
                }
                u.set(
                    this,
                    "_maxScroll",
                    u.path(this, &["textField", "maxScrollV"])?,
                )?;
            }
            u.set(indicator, "visible", Flag(true))?;
        }
        if ((u.equals(u.get(this, "_scrollPolicy")?, u.text("off")))
            || ((u.equals(u.get(this, "_scrollPolicy")?, u.text("auto")))
                && (u.equals(u.path(this, &["textField", "maxScrollV"])?, Number(1.0)))))
            && (u.truth(u.get(this, "_autoScrollBar")?))
            && (u.truth(u.get(indicator, "visible")?))
        {
            u.set(indicator, "visible", Flag(false))?;
            if !text_element.missing() {
                u.send(
                    u.get(this, "constraints")?,
                    "update",
                    &[u.get(this, "availableWidth")?, u.get(this, "_height")?],
                )?;
                u.send(this, "invalidate", &[])?;
            }
        }
        u.send(
            u.get(this, "textField")?,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "SCROLL")?])?],
        )?;
        if !u.equals(u.get(indicator, "enabled")?, u.get(this, "enabled")?) {
            u.set(indicator, "enabled", u.get(this, "enabled")?)?;
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.TextInput", "updateText", &[])?;
        u.send(this, "updateScrollBar", &[])?;
        Ok(Undefined)
    }

    fn update_text_field(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_resetScrollPosition", Flag(true))?;
        u.base_send(
            this,
            "scaleform.clik.controls.TextInput",
            "updateTextField",
            &[],
        )?;
        Ok(Undefined)
    }

    fn handle_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "position", u.path(this, &["_scrollBar", "position"])?)?;
        Ok(Undefined)
    }

    fn block_mouse_wheel(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(event, "stopPropagation", &[])?;
        Ok(Undefined)
    }

    fn handle_text_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !u.equals(
            u.get(this, "_maxScroll")?,
            u.path(this, &["textField", "maxScrollV"])?,
        ) {
            u.send(this, "updateScrollBar", &[])?;
        }
        u.base_send(
            this,
            "scaleform.clik.controls.TextInput",
            "handleTextChange",
            &[event],
        )?;
        Ok(Undefined)
    }

    fn on_scroller(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_resetScrollPosition")?) {
            u.set(
                u.get(this, "textField")?,
                "scrollV",
                u.get(this, "_position")?,
            )?;
        } else {
            u.set(this, "_position", u.path(this, &["textField", "scrollV"])?)?;
        }
        u.set(this, "_resetScrollPosition", Flag(false))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_scrollPolicy", u.text("auto"))?;
        u.set(this, "_position", Number(1.0))?;
        u.set(this, "_maxScroll", Number(1.0))?;
        u.set(
            this,
            "_thumbOffset",
            u.record(&[("top", Number(0.0)), ("bottom", Number(0.0))]),
        )?;
        u.set(this, "_minThumbSize", Number(1.0))?;
        u.base_init(this, "scaleform.clik.controls.TextInput", &[])?;
        Ok(Undefined)
    }
}

pub mod text_input {
    use super::*;
    pub const TEXT_INPUT: Panel = Panel {
        name: "scaleform.clik.controls.TextInput",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("defaultTextFormat", Kind::Reference),
            Field("constraintsDisabled", Kind::Boolean),
            Field("_text", Kind::String),
            Field("_displayAsPassword", Kind::Boolean),
            Field("_maxChars", Kind::Uint),
            Field("_editable", Kind::Boolean),
            Field("_selectable", Kind::Boolean),
            Field("_actAsButton", Kind::Boolean),
            Field("_alwaysShowSelection", Kind::Boolean),
            Field("_isHtml", Kind::Boolean),
            Field("_state", Kind::String),
            Field("_newFrame", Kind::String),
            Field("_textFormat", Kind::Reference),
            Field("_usingDefaultTextFormat", Kind::Boolean),
            Field("_defaultText", Kind::String),
            Field("hscroll", Kind::Number),
            Field("textField", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Write("textSize", set_text_size),
            Read("text", get_text),
            Write("text", set_text),
            Read("htmlText", get_html_text),
            Write("htmlText", set_html_text),
            Read("defaultText", get_default_text),
            Write("defaultText", set_default_text),
            Read("displayAsPassword", get_display_as_password),
            Write("displayAsPassword", set_display_as_password),
            Read("maxChars", get_max_chars),
            Write("maxChars", set_max_chars),
            Read("selectable", get_selectable),
            Write("selectable", set_selectable),
            Read("editable", get_editable),
            Write("editable", set_editable),
            Read("tabEnabled", get_tab_enabled),
            Write("tabEnabled", set_tab_enabled),
            Read("tabIndex", get_tab_index),
            Write("tabIndex", set_tab_index),
            Read("actAsButton", get_act_as_button),
            Write("actAsButton", set_act_as_button),
            Read("alwaysShowSelection", get_always_show_selection),
            Write("alwaysShowSelection", set_always_show_selection),
            Read("length", get_length),
            Read("defaultState", get_default_state),
            Method("getTextFormat", get_text_format),
            Method("appendText", append_text),
            Method("appendHtml", append_html),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("updateTextField", update_text_field),
            Method("handleTextFieldFocusIn", handle_text_field_focus_in),
            Method("updateText", update_text),
            Method("setState", set_state),
            Method("updateAfterStateChange", update_after_state_change),
            Method("handleRollOver", handle_roll_over),
            Method("handleRollOut", handle_roll_out),
            Method("handleMouseDown", handle_mouse_down),
            Method("handleTextChange", handle_text_change),
        ],
        start: None,
        create: Some(build),
    };

    fn pre_initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.set(
                this,
                "constraints",
                u.construct(
                    u.class("scaleform.clik.utils.Constraints")?,
                    &[this, u.text("counterScale")],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "tabEnabled",
            Flag(false),
        )?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", u.get(this, "enabled")?)?,
        )?;
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        u.set(
            this,
            "_textFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        u.set(
            this,
            "defaultTextFormat",
            u.construct(u.class("TextFormat")?, &[])?,
        )?;
        u.set(u.get(this, "defaultTextFormat")?, "italic", Flag(true))?;
        u.set(
            u.get(this, "defaultTextFormat")?,
            "color",
            Number(11184810.0),
        )?;
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.set(this, "mouseChildren", value)?;
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "tabEnabled",
            Flag(false),
        )?;
        u.set(this, "tabChildren", u.get(this, "_focusable")?)?;
        u.send(this, "setState", &[u.get(this, "defaultState")?])?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_focusable", value)?;
        if (!(u.truth(u.get(this, "_focusable")?))) && (u.truth(u.get(this, "enabled")?)) {
            u.set(this, "tabChildren", Flag(false))?;
        }
        u.send(this, "changeFocus", &[])?;
        if (u.truth(u.get(this, "_focusable")?)) && (u.truth(u.get(this, "editable")?)) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "handleMouseDown")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        } else {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "handleMouseDown")?,
                    Flag(false),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn set_text_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(u.get(this, "_textFormat")?, "size", value)?;
        u.set(u.get(this, "defaultTextFormat")?, "size", value)?;
        if ((u.truth(u.get(this, "_focused")?)) || (!u.equals(u.get(this, "_text")?, u.text(""))))
            || (u.equals(u.get(this, "_defaultText")?, u.text("")))
        {
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.get(this, "_textFormat")?,
            )?;
            u.send(
                u.get(this, "textField")?,
                "setTextFormat",
                &[u.get(this, "_textFormat")?],
            )?;
        } else {
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.get(this, "defaultTextFormat")?,
            )?;
            u.send(
                u.get(this, "textField")?,
                "setTextFormat",
                &[u.get(this, "defaultTextFormat")?],
            )?;
        }
        Ok(Undefined)
    }

    fn get_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_isHtml", Flag(false))?;
        u.set(this, "_text", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_html_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn set_html_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_isHtml", Flag(true))?;
        u.set(this, "_text", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_default_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_defaultText")?, Kind::String))
    }

    fn set_default_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_defaultText", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_display_as_password(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_displayAsPassword")?)))
    }

    fn set_display_as_password(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_displayAsPassword", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(u.get(this, "textField")?, "displayAsPassword", value)?;
        }
        Ok(Undefined)
    }

    fn get_max_chars(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_maxChars")?) as u32)))
    }

    fn set_max_chars(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_maxChars", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(u.get(this, "textField")?, "maxChars", value)?;
        }
        Ok(Undefined)
    }

    fn get_selectable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_editable")?)))
    }

    fn set_selectable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selectable", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(
                u.get(this, "textField")?,
                "selectable",
                u.get(this, "_selectable")?,
            )?;
        }
        u.set(this, "focusable", value)?;
        Ok(Undefined)
    }

    fn get_editable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_editable")?)))
    }

    fn set_editable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_editable", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(
                u.get(this, "textField")?,
                "type",
                if (u.truth(u.get(this, "_editable")?)) && (u.truth(u.get(this, "enabled")?)) {
                    u.get(u.class("TextFieldType")?, "INPUT")?
                } else {
                    u.get(u.class("TextFieldType")?, "DYNAMIC")?
                },
            )?;
        }
        u.set(this, "focusable", value)?;
        Ok(Undefined)
    }

    fn get_tab_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.path(this, &["textField", "tabEnabled"])?)))
    }

    fn set_tab_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "textField")?, "tabEnabled", value)?;
        Ok(Undefined)
    }

    fn get_tab_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["textField", "tabIndex"])?),
        )))
    }

    fn set_tab_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(u.get(this, "textField")?, "tabIndex", value)?;
        Ok(Undefined)
    }

    fn get_act_as_button(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_actAsButton")?)))
    }

    fn set_act_as_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "_actAsButton")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_actAsButton", value)?;
        if u.truth(value) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "handleRollOver")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "handleRollOut")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        } else {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                    u.get(this, "handleRollOver")?,
                    Flag(false),
                ],
            )?;
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                    u.get(this, "handleRollOut")?,
                    Flag(false),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn get_always_show_selection(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_alwaysShowSelection")?)))
    }

    fn set_always_show_selection(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_alwaysShowSelection", value)?;
        if !u.get(this, "textField")?.missing() {
            u.set(u.get(this, "textField")?, "alwaysShowSelection", value)?;
        }
        Ok(Undefined)
    }

    fn get_length(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["textField", "length"])?) as u32,
        )))
    }

    fn get_default_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if !(u.truth(u.get(this, "enabled")?)) {
                u.text("disabled")
            } else {
                if u.truth(u.get(this, "focused")?) {
                    u.text("focused")
                } else {
                    u.text("default")
                }
            },
            Kind::String,
        ))
    }

    fn get_text_format(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_textFormat")
    }

    fn append_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_text", u.plus(u.get(this, "_text")?, value))?;
        u.set(this, "_isHtml", Flag(false))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn append_html(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_text", u.plus(u.get(this, "_text")?, value))?;
        u.set(this, "_isHtml", Flag(true))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let mut nex_space_pos: Value;
        let next_space_line: Value;
        let caret_line: Value;
        let nex_caret_pos: Value;
        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        let nav_equivalent = u.coerce(u.path(event, &["details", "navEquivalent"])?, Kind::String);
        if (((u.equals(
            nav_equivalent,
            u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?,
        )) || (u.equals(
            nav_equivalent,
            u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?,
        ))) && (u.truth(u.get(details, "ctrlKey")?)))
            && (u.equals(u.get(details, "value")?, u.text("keyDown")))
        {
            if u.equals(
                nav_equivalent,
                u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?,
            ) {
                nex_space_pos = Number(f64::from(u.int(u.send(
                    u.path(this, &["textField", "text"])?,
                    "indexOf",
                    &[u.text(" "), u.path(this, &["textField", "caretIndex"])?],
                )?)));
                if u.equals(nex_space_pos, Number(-1.0)) {
                    nex_space_pos =
                        Number(f64::from(u.int(u.path(this, &["textField", "length"])?)));
                }
                caret_line = Number(f64::from(u.int(u.send(
                    u.get(this, "textField")?,
                    "getLineIndexOfChar",
                    &[u.path(this, &["textField", "caretIndex"])?],
                )?)));
                next_space_line = Number(f64::from(u.int(u.send(
                    u.get(this, "textField")?,
                    "getLineIndexOfChar",
                    &[nex_space_pos],
                )?)));
                if u.compare(caret_line, next_space_line, Comparison::Less) {
                    nex_caret_pos = Number(f64::from(u.int(Number(
                        (u.number(u.plus(
                            u.send(u.get(this, "textField")?, "getLineOffset", &[caret_line])?,
                            u.send(u.get(this, "textField")?, "getLineLength", &[caret_line])?,
                        ))) - (2.0),
                    ))));
                    if !u.equals(
                        u.path(this, &["textField", "caretIndex"])?,
                        u.plus(nex_caret_pos, Number(1.0)),
                    ) {
                        nex_space_pos = Number(f64::from(u.int(nex_caret_pos)));
                    } else {
                        nex_space_pos = Number(f64::from(u.int(Number(
                            (u.number(u.send(
                                u.get(this, "textField")?,
                                "getLineOffset",
                                &[u.plus(caret_line, Number(1.0))],
                            )?)) - (1.0),
                        ))));
                    }
                }
            } else {
                nex_space_pos = Number(f64::from(
                    u.int(u.path(this, &["textField", "caretIndex"])?),
                ));

                while u.compare(nex_space_pos, Number(0.0), Comparison::Greater) {
                    u.iteration()?;
                    if u.equals(
                        u.send(
                            u.path(this, &["textField", "text"])?,
                            "charAt",
                            &[Number((u.number(nex_space_pos)) - (2.0))],
                        )?,
                        u.text(" "),
                    ) {
                        break;
                    }
                    nex_space_pos =
                        Number(f64::from(u.int(Number((u.number(nex_space_pos)) - 1.0))));
                }
                caret_line = Number(f64::from(u.int(u.send(
                    u.get(this, "textField")?,
                    "getLineIndexOfChar",
                    &[u.path(this, &["textField", "caretIndex"])?],
                )?)));
                next_space_line = Number(f64::from(u.int(u.send(
                    u.get(this, "textField")?,
                    "getLineIndexOfChar",
                    &[nex_space_pos],
                )?)));
                if u.compare(caret_line, next_space_line, Comparison::Greater) {
                    nex_caret_pos = Number(f64::from(u.int(u.plus(
                        u.send(u.get(this, "textField")?, "getLineOffset", &[caret_line])?,
                        Number(1.0),
                    ))));
                    if !u.equals(
                        u.path(this, &["textField", "caretIndex"])?,
                        Number((u.number(nex_caret_pos)) - (1.0)),
                    ) {
                        nex_space_pos = Number(f64::from(u.int(nex_caret_pos)));
                    } else {
                        nex_space_pos = Number(f64::from(u.int(u.send(
                            u.get(this, "textField")?,
                            "getLineOffset",
                            &[caret_line],
                        )?)));
                    }
                }
            }
            if !u.equals(nex_space_pos, Number(-1.0)) {
                u.send(
                    u.get(this, "textField")?,
                    "setSelection",
                    &[nex_space_pos, nex_space_pos],
                )?;
                u.set(event, "handled", Flag(true))?;
            }
        }
        if ((u.equals(
            nav_equivalent,
            u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?,
        )) && (u.equals(
            u.path(this, &["textField", "caretIndex"])?,
            u.path(this, &["textField", "selectionEndIndex"])?,
        ))) && (!u.equals(
            u.path(this, &["textField", "selectionEndIndex"])?,
            u.path(this, &["textField", "selectionBeginIndex"])?,
        )) {
            u.set(event, "handled", Flag(true))?;
        }
        if (u.equals(u.get(details, "value")?, u.text("keyDown")))
            || (u.equals(u.get(details, "value")?, u.text("keyHold")))
        {
            return Ok(Undefined);
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK TextInput "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textField"),
                    u.get(this, "textField")?,
                    u.get(u.class("scaleform.clik.utils.Constraints")?, "ALL")?,
                ],
            )?;
        }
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
            u.get(this, "textField")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "handleTextFieldFocusIn")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if (u.truth(u.get(this, "focusable")?)) && (u.truth(u.get(this, "editable")?)) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "handleMouseDown")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        u.send(
            this,
            "setState",
            &[u.get(this, "defaultState")?, u.text("default")],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            if u.truth(u.get(this, "_newFrame")?) {
                u.send(this, "gotoAndPlay", &[u.get(this, "_newFrame")?])?;
                u.set(this, "_newFrame", Null)?;
            }
            u.send(this, "updateAfterStateChange", &[])?;
            u.send(this, "updateTextField", &[])?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ComponentEvent")?,
                    &[u.text("stateChange")],
                )?],
            )?;
            u.send(this, "invalidate", &[u.text("size")])?;
        } else if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateText", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_width")?, u.get(this, "_height")?],
            )?;
            if !(u.truth(u.get(this, "constraintsDisabled")?)) {
                u.send(
                    u.get(this, "constraints")?,
                    "update",
                    &[u.get(this, "_width")?, u.get(this, "_height")?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "setState", &[u.get(this, "defaultState")?])?;
        Ok(Undefined)
    }

    fn update_text_field(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "textField")?.missing() {
            return Ok(Undefined);
        }
        u.send(this, "updateText", &[])?;
        u.set(
            u.get(this, "textField")?,
            "maxChars",
            u.get(this, "_maxChars")?,
        )?;
        u.set(
            u.get(this, "textField")?,
            "alwaysShowSelection",
            u.get(this, "_alwaysShowSelection")?,
        )?;
        u.set(
            u.get(this, "textField")?,
            "selectable",
            if u.truth(u.get(this, "enabled")?) {
                {
                    let test = u.get(this, "_editable")?;
                    if u.truth(test) {
                        test
                    } else {
                        u.get(this, "_selectable")?
                    }
                }
            } else {
                u.get(this, "enabled")?
            },
        )?;
        u.set(
            u.get(this, "textField")?,
            "type",
            if (u.truth(u.get(this, "_editable")?)) && (u.truth(u.get(this, "enabled")?)) {
                u.get(u.class("TextFieldType")?, "INPUT")?
            } else {
                u.get(u.class("TextFieldType")?, "DYNAMIC")?
            },
        )?;
        u.set(u.get(this, "textField")?, "tabEnabled", {
            let test = {
                let test = u.get(this, "_editable")?;
                if !u.truth(test) {
                    test
                } else {
                    u.get(this, "enabled")?
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.get(this, "_focusable")?
            }
        })?;
        u.send(
            u.get(this, "textField")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "handleTextChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.truth(u.send(
            u.get(this, "textField")?,
            "hasEventListener",
            &[u.get(u.class("FocusEvent")?, "FOCUS_IN")?],
        )?) {
            u.send(
                u.get(this, "textField")?,
                "removeEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                    u.get(this, "handleTextFieldFocusIn")?,
                    Flag(false),
                ],
            )?;
        }
        u.send(
            u.get(this, "textField")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "handleTextFieldFocusIn")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn handle_text_field_focus_in(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.send(
                u.class("scaleform.clik.managers.FocusHandler")?,
                "getInstance",
                &[],
            )?,
            "setFocus",
            &[this],
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_focused")?)) && (u.truth(u.get(this, "_usingDefaultTextFormat")?))
        {
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.get(this, "_textFormat")?,
            )?;
            u.set(this, "_usingDefaultTextFormat", Flag(false))?;
            if (u.truth(u.get(this, "_displayAsPassword")?))
                && (!(u.truth(u.path(this, &["textField", "displayAsPassword"])?)))
            {
                u.set(u.get(this, "textField")?, "displayAsPassword", Flag(true))?;
            }
        }
        if !u.equals(u.get(this, "_text")?, u.text("")) {
            if u.truth(u.get(this, "_isHtml")?) {
                u.set(u.get(this, "textField")?, "htmlText", u.get(this, "_text")?)?;
            } else {
                u.set(u.get(this, "textField")?, "text", u.get(this, "_text")?)?;
            }
        } else {
            u.set(u.get(this, "textField")?, "text", u.text(""))?;
            if (!(u.truth(u.get(this, "_focused")?)))
                && (!u.equals(u.get(this, "_defaultText")?, u.text("")))
            {
                if u.truth(u.get(this, "_displayAsPassword")?) {
                    u.set(u.get(this, "textField")?, "displayAsPassword", Flag(false))?;
                }
                u.set(
                    u.get(this, "textField")?,
                    "text",
                    u.get(this, "_defaultText")?,
                )?;
                u.set(this, "_usingDefaultTextFormat", Flag(true))?;
                if !u.get(this, "defaultTextFormat")?.missing() {
                    u.send(
                        u.get(this, "textField")?,
                        "setTextFormat",
                        &[u.get(this, "defaultTextFormat")?],
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rest = u.list(args.get(0..).unwrap_or_default());

        let new_state: Value;
        let mut frame_label: Value;
        if u.equals(u.get(rest, "length")?, Number(1.0)) {
            new_state = u.coerce(
                u.send(u.at(rest, Number(0.0))?, "toString", &[])?,
                Kind::String,
            );
            if (!u.equals(u.get(this, "_state")?, new_state))
                && (u.truth(u.at(u.get(this, "_labelHash")?, new_state)?))
            {
                u.set(this, "_state", u.set(this, "_newFrame", new_state)?)?;
                u.send(this, "invalidateState", &[])?;
            }
            return Ok(Undefined);
        }
        let count = Number(f64::from(u.int(u.get(rest, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            frame_label = u.coerce(u.send(u.at(rest, i)?, "toString", &[])?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, frame_label)?) {
                u.set(this, "_state", u.set(this, "_newFrame", frame_label)?)?;
                u.send(this, "invalidateState", &[])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let num_controllers: Value;
        let mut i: Value;
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "constraints")?,
            "updateElement",
            &[u.text("textField"), u.get(this, "textField")?],
        )?;
        if u.truth(u.get(this, "_focused")?) {
            if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isScaleform")?) {
                num_controllers = Number(f64::from(
                    u.int(u.get(u.class("scaleform.gfx.Extensions")?, "numControllers")?) as u32,
                ));
                i = Number(0.0);

                while u.compare(i, num_controllers, Comparison::Less) {
                    u.iteration()?;
                    if u.equals(
                        u.send(u.class("scaleform.gfx.FocusManager")?, "getFocus", &[i])?,
                        this,
                    ) {
                        u.send(
                            u.class("scaleform.gfx.FocusManager")?,
                            "setFocus",
                            &[u.get(this, "textField")?, i],
                        )?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
            } else {
                u.set(u.get(this, "stage")?, "focus", u.get(this, "textField")?)?;
            }
        }
        Ok(Undefined)
    }

    fn handle_roll_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "focused")?)) || (!(u.truth(u.get(this, "enabled")?))) {
            return Ok(Undefined);
        }
        u.send(this, "setState", &[u.text("over")])?;
        Ok(Undefined)
    }

    fn handle_roll_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "focused")?)) || (!(u.truth(u.get(this, "enabled")?))) {
            return Ok(Undefined);
        }
        u.send(this, "setState", &[u.text("out"), u.text("default")])?;
        Ok(Undefined)
    }

    fn handle_mouse_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (u.truth(u.get(this, "focused")?)) || (!(u.truth(u.get(this, "enabled")?))) {
            return Ok(Undefined);
        }
        if u.is(event, u.class("scaleform.gfx.MouseEventEx")?) {
            u.send(
                u.class("scaleform.gfx.FocusManager")?,
                "setFocus",
                &[
                    u.get(this, "textField")?,
                    u.get(
                        u.cast(event, u.class("scaleform.gfx.MouseEventEx")?),
                        "mouseIdx",
                    )?,
                ],
            )?;
        } else {
            u.set(u.get(this, "stage")?, "focus", u.get(this, "textField")?)?;
        }
        Ok(Undefined)
    }

    fn handle_text_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_text",
            if u.truth(u.get(this, "_isHtml")?) {
                u.path(this, &["textField", "htmlText"])?
            } else {
                u.path(this, &["textField", "text"])?
            },
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_text", u.text(""))?;
        u.set(this, "_editable", Flag(true))?;
        u.set(this, "_selectable", Flag(true))?;
        u.set(this, "_state", u.text("default"))?;
        u.set(this, "_usingDefaultTextFormat", Flag(true))?;
        u.set(this, "_defaultText", u.text(""))?;
        u.set(this, "hscroll", Number(0.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod tile_list {
    use super::*;
    pub const TILE_LIST: Panel = Panel {
        name: "scaleform.clik.controls.TileList",
        base: "scaleform.clik.controls.CoreList",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("wrapping", Kind::String),
            Field("thumbOffset", Kind::Reference),
            Field("thumbSizeFactor", Kind::Number),
            Field("externalColumnCount", Kind::Number),
            Field("_rowHeight", Kind::Number),
            Field("_autoRowHeight", Kind::Number),
            Field("_totalRows", Kind::Number),
            Field("_columnWidth", Kind::Number),
            Field("_autoColumnWidth", Kind::Number),
            Field("_totalColumns", Kind::Uint),
            Field("_scrollPosition", Kind::Uint),
            Field("_autoScrollBar", Kind::Boolean),
            Field("_scrollBarValue", Kind::Reference),
            Field("_margin", Kind::Number),
            Field("_padding", Kind::Reference),
            Field("_direction", Kind::String),
            Field("_siWidth", Kind::Number),
            Field("_noIndex", Kind::Boolean),
            Field("_scrollBar", Kind::Reference),
            Method("initialize", initialize),
            Read("scrollBar", get_scroll_bar),
            Write("scrollBar", set_scroll_bar),
            Read("rowHeight", get_row_height),
            Write("rowHeight", set_row_height),
            Read("columnWidth", get_column_width),
            Write("columnWidth", set_column_width),
            Read("rowCount", get_row_count),
            Write("rowCount", set_row_count),
            Read("columnCount", get_column_count),
            Write("columnCount", set_column_count),
            Read("direction", get_direction),
            Write("direction", set_direction),
            Write("selectedIndex", set_selected_index),
            Read("margin", get_margin),
            Write("margin", set_margin),
            Read("padding", get_padding),
            Write("padding", set_padding),
            Write("inspectablePadding", set_inspectable_padding),
            Read("availableWidth", get_available_width),
            Read("availableHeight", get_available_height),
            Read("scrollPosition", get_scroll_position),
            Write("scrollPosition", set_scroll_position),
            Read("noIndexOnLostFocus", get_no_index_on_lost_focus),
            Write("noIndexOnLostFocus", set_no_index_on_lost_focus),
            Method("getRendererAt", get_renderer_at),
            Method("scrollToIndex", scroll_to_index),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("createScrollBar", create_scroll_bar),
            Method("calculateRendererTotal", calculate_renderer_total),
            Method("updateSelectedIndex", update_selected_index),
            Method("refreshData", refresh_data),
            Method("drawLayout", draw_layout),
            Method("changeFocus", change_focus),
            Method("populateData", populate_data),
            Method("drawScrollBar", draw_scroll_bar),
            Method("updateScrollBar", update_scroll_bar),
            Method("handleScroll", handle_scroll),
            Method("scrollList", scroll_list),
            Method("blockMouseWheel", block_mouse_wheel),
        ],
        start: None,
        create: Some(build),
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.CoreList", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_scrollBar")
    }

    fn set_scroll_bar(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_scrollBarValue", value)?;
        u.send(this, "invalidate", &[u.text("scrollBar")])?;
        Ok(Undefined)
    }

    fn get_row_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.truth(u.builtin(Builtin::IsNan, &[u.get(this, "_autoRowHeight")?])?) {
                u.get(this, "_rowHeight")?
            } else {
                u.get(this, "_autoRowHeight")?
            },
        )))
    }

    fn set_row_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        if u.equals(value, Number(0.0)) {
            value = Number(f64::NAN);
            if u.truth(u.get(this, "_inspector")?) {
                return Ok(Undefined);
            }
        }
        u.set(this, "_rowHeight", value)?;
        u.set(this, "_autoRowHeight", Number(f64::NAN))?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn get_column_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            if u.truth(u.builtin(Builtin::IsNan, &[u.get(this, "_autoColumnWidth")?])?) {
                u.get(this, "_columnWidth")?
            } else {
                u.get(this, "_autoColumnWidth")?
            },
        )))
    }

    fn set_column_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        if u.equals(value, Number(0.0)) {
            value = Number(f64::NAN);
            if u.truth(u.get(this, "_inspector")?) {
                return Ok(Undefined);
            }
        }
        u.set(this, "_columnWidth", value)?;
        u.set(this, "_autoColumnWidth", Number(f64::NAN))?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn get_row_count(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.get(this, "_totalRenderers")?) as u32
        )))
    }

    fn set_row_count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut h = Number(u.number(u.get(this, "rowHeight")?));
        if u.truth(u.builtin(Builtin::IsNan, &[h])?) {
            u.send(
                this,
                "calculateRendererTotal",
                &[
                    u.get(this, "availableWidth")?,
                    u.get(this, "availableHeight")?,
                ],
            )?;
            h = Number(u.number(u.get(this, "rowHeight")?));
        }
        u.set(
            this,
            "height",
            u.add(&[
                Number((u.number(h)) * (u.number(value))),
                Number((u.number(u.get(this, "margin")?)) * (2.0)),
                u.path(this, &["padding", "vertical"])?,
                if (u.equals(u.get(this, "_direction")?, u.text("horizontal")))
                    && (u.truth(u.get(this, "_autoScrollBar")?))
                {
                    u.send(u.class("Math")?, "round", &[u.get(this, "_siWidth")?])?
                } else {
                    Number(0.0)
                },
            ]),
        )?;
        u.set(this, "_totalRows", value)?;
        Ok(Undefined)
    }

    fn get_column_count(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.get(this, "_totalColumns")?) as u32
        )))
    }

    fn set_column_count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut w = Number(u.number(u.get(this, "columnWidth")?));
        if u.truth(u.builtin(Builtin::IsNan, &[w])?) {
            u.send(
                this,
                "calculateRendererTotal",
                &[
                    u.get(this, "availableWidth")?,
                    u.get(this, "availableHeight")?,
                ],
            )?;
            w = Number(u.number(u.get(this, "columnWidth")?));
        }
        u.set(
            this,
            "width",
            u.add(&[
                Number((u.number(w)) * (u.number(value))),
                Number((u.number(u.get(this, "margin")?)) * (2.0)),
                u.path(this, &["padding", "horizontal"])?,
                if (u.equals(u.get(this, "_direction")?, u.text("vertical")))
                    && (u.truth(u.get(this, "_autoScrollBar")?))
                {
                    u.send(u.class("Math")?, "round", &[u.get(this, "_siWidth")?])?
                } else {
                    Number(0.0)
                },
            ]),
        )?;
        Ok(Undefined)
    }

    fn get_direction(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_direction")?, Kind::String))
    }

    fn set_direction(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(value, u.get(this, "_direction")?) {
            return Ok(Undefined);
        }
        u.set(this, "_direction", value)?;
        u.send(this, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        if (u.equals(value, u.get(this, "_selectedIndex")?))
            || (u.equals(value, u.get(this, "_newSelectedIndex")?))
        {
            return Ok(Undefined);
        }
        u.set(this, "_newSelectedIndex", value)?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        Ok(Undefined)
    }

    fn get_margin(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_margin")?)))
    }

    fn set_margin(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_margin", value)?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn get_padding(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_padding")
    }

    fn set_padding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_padding", value)?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn set_inspectable_padding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(u.get(this, "componentInspectorSetting")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "padding",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[
                    u.get(value, "top")?,
                    u.get(value, "right")?,
                    u.get(value, "bottom")?,
                    u.get(value, "left")?,
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn get_available_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            ((u.number(u.send(u.class("Math")?, "round", &[u.get(this, "_width")?])?))
                - ((u.number(u.get(this, "margin")?)) * (2.0)))
                - (u.number(
                    if (u.equals(u.get(this, "_direction")?, u.text("vertical")))
                        && (u.truth(u.get(this, "_autoScrollBar")?))
                    {
                        u.send(u.class("Math")?, "round", &[u.get(this, "_siWidth")?])?
                    } else {
                        Number(0.0)
                    },
                )),
        ))
    }

    fn get_available_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            ((u.number(u.send(u.class("Math")?, "round", &[u.get(this, "_height")?])?))
                - ((u.number(u.get(this, "margin")?)) * (2.0)))
                - (u.number(
                    if (u.equals(u.get(this, "_direction")?, u.text("horizontal")))
                        && (u.truth(u.get(this, "_autoScrollBar")?))
                    {
                        u.send(u.class("Math")?, "round", &[u.get(this, "_siWidth")?])?
                    } else {
                        Number(0.0)
                    },
                )),
        ))
    }

    fn get_scroll_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_scrollPosition")?)))
    }

    fn set_scroll_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));

        let max_scroll_position = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                ((u.number(u.path(this, &["_dataProvider", "length"])?))
                    - ((u.number(u.get(this, "_totalRows")?))
                        * (u.number(u.get(this, "_totalColumns")?))))
                    / (u.number(
                        if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                            u.get(this, "_totalRows")?
                        } else {
                            u.get(this, "_totalColumns")?
                        },
                    )),
            )],
        )?));
        value = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        max_scroll_position,
                        u.send(u.class("Math")?, "round", &[value])?,
                    ],
                )?,
            ],
        )?));
        if u.equals(u.get(this, "_scrollPosition")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_scrollPosition", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_no_index_on_lost_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_noIndex")?)))
    }

    fn set_no_index_on_lost_focus(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_renderer_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let offset = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))),
        ));

        if u.get(this, "_renderers")?.missing() {
            return Ok(Null);
        }
        let renderer_index = Number(f64::from(u.int(Number(
            (u.number(index))
                - ((u.number(offset))
                    * (u.number(
                        if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                            u.get(this, "_totalRows")?
                        } else {
                            u.get(this, "_totalColumns")?
                        },
                    ))),
        )) as u32));
        if u.compare(
            renderer_index,
            u.path(this, &["_renderers", "length"])?,
            Comparison::GreaterEqual,
        ) {
            return Ok(Null);
        }
        Ok(u.cast(
            u.at(u.get(this, "_renderers")?, renderer_index)?,
            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
        ))
    }

    fn scroll_to_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if u.equals(u.get(this, "_totalRenderers")?, Number(0.0)) {
            return Ok(Undefined);
        }
        let factor = Number(u.number(
            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                u.get(this, "_totalRows")?
            } else {
                u.get(this, "_totalColumns")?
            },
        ));
        let start_index = Number((u.number(u.get(this, "_scrollPosition")?)) * (u.number(factor)));
        if u.equals(factor, Number(0.0)) {
            return Ok(Undefined);
        }
        if (u.compare(index, start_index, Comparison::GreaterEqual))
            && (u.compare(
                index,
                u.plus(
                    start_index,
                    Number(
                        (u.number(u.get(this, "_totalRows")?))
                            * (u.number(u.get(this, "_totalColumns")?)),
                    ),
                ),
                Comparison::Less,
            ))
        {
            return Ok(Undefined);
        }
        if u.compare(index, start_index, Comparison::Less) {
            u.set(
                this,
                "scrollPosition",
                Number(f64::from(
                    (u.int(Number((u.number(index)) / (u.number(factor)))))
                        .wrapping_shr(0_i32 as u32),
                )),
            )?;
        } else {
            u.set(
                this,
                "scrollPosition",
                u.plus(
                    Number(
                        (u.number(u.send(
                            u.class("Math")?,
                            "floor",
                            &[Number((u.number(index)) / (u.number(factor)))],
                        )?)) - (u.number(
                            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                                u.get(this, "_totalColumns")?
                            } else {
                                u.get(this, "_totalRows")?
                            },
                        )),
                    ),
                    Number(1.0),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        let renderer = u.send(
            this,
            "getRendererAt",
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "_scrollPosition")?,
            ],
        )?;
        if !renderer.missing() {
            u.send(renderer, "handleInput", &[event])?;
            if u.truth(u.get(event, "handled")?) {
                return Ok(Undefined);
            }
        }
        let details = u.get(event, "details")?;
        let key_press = Flag(u.truth({
            let test = Flag(u.equals(u.get(details, "value")?, u.text("keyDown")));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(details, "value")?, u.text("keyHold")))
            }
        }));
        let mut next_index = Number(f64::from(u.int(Number(-1.0))));
        let nav = u.coerce(u.get(details, "navEquivalent")?, Kind::String);
        if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
            'choice1: {
                let case_value = nav;
                let choice = if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?
                {
                    0
                } else if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?
                {
                    1
                } else if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "UP")?
                {
                    2
                } else if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "DOWN")?
                {
                    3
                } else {
                    4
                };
                if choice == 0 {
                    next_index = Number(f64::from(
                        u.int(u.plus(u.get(this, "_selectedIndex")?, u.get(this, "_totalRows")?)),
                    ));
                    break 'choice1;
                }
                if choice <= 1 {
                    next_index = Number(f64::from(u.int(Number(
                        (u.number(u.get(this, "_selectedIndex")?))
                            - (u.number(u.get(this, "_totalRows")?)),
                    ))));
                    break 'choice1;
                }
                if choice <= 2 {
                    next_index = Number(f64::from(
                        u.int(Number((u.number(u.get(this, "_selectedIndex")?)) - (1.0))),
                    ));
                    break 'choice1;
                }
                if choice <= 3 {
                    next_index = Number(f64::from(
                        u.int(u.plus(u.get(this, "_selectedIndex")?, Number(1.0))),
                    ));
                    break 'choice1;
                }
            }
        } else {
            'choice2: {
                let case_value = nav;
                let choice = if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "DOWN")?
                {
                    0
                } else if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "UP")?
                {
                    1
                } else if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?
                {
                    2
                } else if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?
                {
                    3
                } else {
                    4
                };
                if choice == 0 {
                    next_index = Number(f64::from(u.int(u.plus(
                        u.get(this, "_selectedIndex")?,
                        u.get(this, "_totalColumns")?,
                    ))));
                    break 'choice2;
                }
                if choice <= 1 {
                    next_index = Number(f64::from(u.int(Number(
                        (u.number(u.get(this, "_selectedIndex")?))
                            - (u.number(u.get(this, "_totalColumns")?)),
                    ))));
                    break 'choice2;
                }
                if choice <= 2 {
                    next_index = Number(f64::from(
                        u.int(Number((u.number(u.get(this, "_selectedIndex")?)) - (1.0))),
                    ));
                    break 'choice2;
                }
                if choice <= 3 {
                    next_index = Number(f64::from(
                        u.int(u.plus(u.get(this, "_selectedIndex")?, Number(1.0))),
                    ));
                    break 'choice2;
                }
            }
        }
        if u.equals(next_index, Number(-1.0)) {
            'choice3: {
                let case_value = nav;
                let choice = if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "HOME")?
                {
                    0
                } else if case_value
                    == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "END")?
                {
                    1
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.constants.NavigationCode")?,
                        "PAGE_DOWN",
                    )?
                {
                    2
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.constants.NavigationCode")?,
                        "PAGE_UP",
                    )?
                {
                    3
                } else {
                    4
                };
                if choice == 0 {
                    next_index = Number(0.0);
                    break 'choice3;
                }
                if choice <= 1 {
                    next_index = Number(f64::from(u.int(Number(
                        (u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0),
                    ))));
                    break 'choice3;
                }
                if choice <= 2 {
                    next_index = Number(f64::from(u.int(u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                            u.plus(
                                u.get(this, "_selectedIndex")?,
                                Number(
                                    (u.number(u.get(this, "_totalColumns")?))
                                        * (u.number(u.get(this, "_totalRows")?)),
                                ),
                            ),
                        ],
                    )?)));
                    break 'choice3;
                }
                if choice <= 3 {
                    next_index = Number(f64::from(u.int(u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(0.0),
                            Number(
                                (u.number(u.get(this, "_selectedIndex")?))
                                    - ((u.number(u.get(this, "_totalColumns")?))
                                        * (u.number(u.get(this, "_totalRows")?))),
                            ),
                        ],
                    )?)));
                    break 'choice3;
                }
            }
        }
        if !u.equals(next_index, Number(-1.0)) {
            if !(u.truth(key_press)) {
                u.set(event, "handled", Flag(true))?;
                return Ok(Undefined);
            }
            if (u.compare(next_index, Number(0.0), Comparison::GreaterEqual))
                && (u.compare(
                    next_index,
                    u.path(this, &["dataProvider", "length"])?,
                    Comparison::Less,
                ))
            {
                u.set(
                    this,
                    "selectedIndex",
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(0.0),
                            u.send(
                                u.class("Math")?,
                                "min",
                                &[
                                    Number(
                                        (u.number(u.path(this, &["_dataProvider", "length"])?))
                                            - (1.0),
                                    ),
                                    next_index,
                                ],
                            )?,
                        ],
                    )?,
                )?;
                u.set(event, "handled", Flag(true))?;
            } else if u.equals(u.get(this, "wrapping")?, u.text("stick")) {
                next_index = Number(f64::from(u.int(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(0.0),
                        u.send(
                            u.class("Math")?,
                            "min",
                            &[
                                Number(
                                    (u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0),
                                ),
                                next_index,
                            ],
                        )?,
                    ],
                )?)));
                if !u.equals(u.get(this, "selectedIndex")?, next_index) {
                    u.set(this, "selectedIndex", next_index)?;
                }
                u.set(event, "handled", Flag(true))?;
            } else if u.equals(u.get(this, "wrapping")?, u.text("wrap")) {
                u.set(
                    this,
                    "selectedIndex",
                    if u.compare(next_index, Number(0.0), Comparison::Less) {
                        Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0))
                    } else {
                        if u.compare(
                            u.get(this, "selectedIndex")?,
                            Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                            Comparison::Less,
                        ) {
                            Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0))
                        } else {
                            Number(0.0)
                        }
                    },
                )?;
                u.set(event, "handled", Flag(true))?;
            }
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK TileList "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.CoreList", "configUI", &[])?;
        if u.get(this, "padding")?.missing() {
            u.set(
                this,
                "padding",
                u.construct(u.class("scaleform.clik.utils.Padding")?, &[])?,
            )?;
        }
        if (u.get(this, "_itemRenderer")?.missing())
            && (!(u.truth(u.get(this, "_usingExternalRenderers")?)))
        {
            u.set(this, "itemRendererName", u.get(this, "_itemRendererName")?)?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("scrollBar")])?) {
            u.send(this, "createScrollBar", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("renderers")])?) {
            u.set(this, "_autoRowHeight", Number(f64::NAN))?;
            u.set(this, "_autoColumnWidth", Number(f64::NAN))?;
            if u.truth(u.get(this, "_usingExternalRenderers")?) {
                u.set(
                    this,
                    "_totalColumns",
                    if u.equals(u.get(this, "externalColumnCount")?, Number(0.0)) {
                        Number(1.0)
                    } else {
                        u.get(this, "externalColumnCount")?
                    },
                )?;
                u.set(
                    this,
                    "_totalRows",
                    u.send(
                        u.class("Math")?,
                        "ceil",
                        &[Number(
                            (u.number(u.path(this, &["_renderers", "length"])?))
                                / (u.number(u.get(this, "_totalColumns")?)),
                        )],
                    )?,
                )?;
            }
        }
        u.base_send(this, "scaleform.clik.controls.CoreList", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateScrollBar", &[])?;
        }
        Ok(Undefined)
    }

    fn create_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut sb = Null;
        let class_ref: Value;
        let sb_inst: Value;
        if u.truth(u.get(this, "_scrollBar")?) {
            u.send(
                u.get(this, "_scrollBar")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "SCROLL")?,
                    u.get(this, "handleScroll")?,
                ],
            )?;
            u.send(
                u.get(this, "_scrollBar")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "handleScroll")?,
                ],
            )?;
            u.set(u.get(this, "_scrollBar")?, "focusTarget", Null)?;
            if u.truth(u.send(
                u.get(this, "container")?,
                "contains",
                &[u.cast(u.get(this, "_scrollBar")?, u.class("DisplayObject")?)],
            )?) {
                u.send(
                    u.get(this, "container")?,
                    "removeChild",
                    &[u.cast(u.get(this, "_scrollBar")?, u.class("DisplayObject")?)],
                )?;
            }
            u.set(this, "_scrollBar", Null)?;
        }
        if (!(u.truth(u.get(this, "_scrollBarValue")?)))
            || (u.equals(u.get(this, "_scrollBarValue")?, u.text("")))
        {
            return Ok(Undefined);
        }
        u.set(this, "_autoScrollBar", Flag(false))?;
        if u.is(u.get(this, "_scrollBarValue")?, u.class("String")?) {
            if !u.get(this, "parent")?.missing() {
                sb = u.cast(
                    u.send(
                        u.get(this, "parent")?,
                        "getChildByName",
                        &[u.send(u.get(this, "_scrollBarValue")?, "toString", &[])?],
                    )?,
                    u.class("scaleform.clik.interfaces.IScrollBar")?,
                );
            }
            if sb.missing() {
                class_ref = u.cast(
                    u.builtin(
                        Builtin::Definition,
                        &[u.send(u.get(this, "_scrollBarValue")?, "toString", &[])?],
                    )?,
                    u.class("Class")?,
                );
                if u.truth(class_ref) {
                    sb = u.cast(
                        u.construct(class_ref, &[])?,
                        u.class("scaleform.clik.interfaces.IScrollBar")?,
                    );
                }
                if u.truth(sb) {
                    u.set(this, "_autoScrollBar", Flag(true))?;
                    sb_inst = u.cast(sb, u.class("Object")?);
                    if (u.truth(sb_inst)) && (u.truth(u.get(this, "thumbOffset")?)) {
                        u.set(sb_inst, "offsetTop", u.path(this, &["thumbOffset", "top"])?)?;
                        u.set(
                            sb_inst,
                            "offsetBottom",
                            u.path(this, &["thumbOffset", "bottom"])?,
                        )?;
                    }
                    u.send(
                        sb,
                        "addEventListener",
                        &[
                            u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                            u.get(this, "blockMouseWheel")?,
                            Flag(false),
                            Number(0.0),
                            Flag(true),
                        ],
                    )?;
                    u.send(
                        u.get(this, "container")?,
                        "addChild",
                        &[u.cast(sb, u.class("DisplayObject")?)],
                    )?;
                }
            }
        } else if u.is(u.get(this, "_scrollBarValue")?, u.class("Class")?) {
            sb = u.cast(
                u.construct(
                    u.cast(u.get(this, "_scrollBarValue")?, u.class("Class")?),
                    &[],
                )?,
                u.class("scaleform.clik.interfaces.IScrollBar")?,
            );
            u.send(
                sb,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                    u.get(this, "blockMouseWheel")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            if !sb.missing() {
                u.set(this, "_autoScrollBar", Flag(true))?;
                u.set(
                    u.cast(sb, u.class("Object")?),
                    "offsetTop",
                    u.path(this, &["thumbOffset", "top"])?,
                )?;
                u.set(
                    u.cast(sb, u.class("Object")?),
                    "offsetBottom",
                    u.path(this, &["thumbOffset", "bottom"])?,
                )?;
                u.send(
                    u.get(this, "container")?,
                    "addChild",
                    &[u.cast(sb, u.class("DisplayObject")?)],
                )?;
            }
        } else {
            sb = u.cast(
                u.get(this, "_scrollBarValue")?,
                u.class("scaleform.clik.interfaces.IScrollBar")?,
            );
        }
        u.set(this, "_scrollBar", sb)?;
        u.set(this, "_siWidth", u.path(this, &["_scrollBar", "width"])?)?;
        u.send(this, "invalidateSize", &[])?;
        if u.get(this, "_scrollBar")?.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_scrollBar")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "SCROLL")?,
                u.get(this, "handleScroll")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "_scrollBar")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "handleScroll")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(u.get(this, "_scrollBar")?, "focusTarget", this)?;
        u.set(u.get(this, "_scrollBar")?, "tabEnabled", Flag(false))?;
        Ok(Undefined)
    }

    fn calculate_renderer_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer: Value;
        let invalid_row_height = Flag(u.truth({
            let test = u.builtin(Builtin::IsNan, &[u.get(this, "_rowHeight")?])?;
            if !u.truth(test) {
                test
            } else {
                u.builtin(Builtin::IsNan, &[u.get(this, "_autoRowHeight")?])?
            }
        }));
        let invalid_column_width = Flag(u.truth({
            let test = u.builtin(Builtin::IsNan, &[u.get(this, "_columnWidth")?])?;
            if !u.truth(test) {
                test
            } else {
                u.builtin(Builtin::IsNan, &[u.get(this, "_autoColumnWidth")?])?
            }
        }));
        if (u.truth(invalid_row_height)) || (u.truth(invalid_column_width)) {
            renderer = u.send(this, "createRenderer", &[Number(0.0)])?;
            if u.truth(invalid_row_height) {
                u.set(this, "_autoRowHeight", u.get(renderer, "height")?)?;
            }
            if u.truth(invalid_column_width) {
                u.set(this, "_autoColumnWidth", u.get(renderer, "width")?)?;
            }
            u.send(this, "cleanUpRenderer", &[renderer])?;
        }
        u.set(
            this,
            "_totalRows",
            Number(f64::from(
                (u.int(Number(
                    (u.number(u.get(this, "availableHeight")?))
                        / (u.number(u.get(this, "rowHeight")?)),
                )))
                .wrapping_shr(0_i32 as u32),
            )),
        )?;
        u.set(
            this,
            "_totalColumns",
            Number(f64::from(
                (u.int(Number(
                    (u.number(u.get(this, "availableWidth")?))
                        / (u.number(u.get(this, "columnWidth")?)),
                )))
                .wrapping_shr(0_i32 as u32),
            )),
        )?;
        u.set(
            this,
            "_totalRenderers",
            Number(
                (u.number(u.get(this, "_totalRows")?)) * (u.number(u.get(this, "_totalColumns")?)),
            ),
        )?;
        Ok(Number(f64::from(
            u.int(u.get(this, "_totalRenderers")?) as u32
        )))
    }

    fn update_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        if u.equals(
            u.get(this, "_selectedIndex")?,
            u.get(this, "_newSelectedIndex")?,
        ) {
            if !(u.truth(u.get(this, "_noIndex")?)) {
                renderer = u.send(
                    this,
                    "getRendererAt",
                    &[
                        u.get(this, "_selectedIndex")?,
                        u.get(this, "scrollPosition")?,
                    ],
                )?;
                if !renderer.missing() {
                    u.set(
                        renderer,
                        "displayFocus",
                        Flag(u.compare(u.get(this, "focused")?, Number(0.0), Comparison::Greater)),
                    )?;
                    u.send(renderer, "validateNow", &[])?;
                }
            }
            return Ok(Undefined);
        }
        if u.equals(u.get(this, "_totalRenderers")?, Number(0.0)) {
            return Ok(Undefined);
        }
        renderer = u.send(
            this,
            "getRendererAt",
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "scrollPosition")?,
            ],
        )?;
        if !renderer.missing() && u.equals(u.get(renderer, "selected")?, Flag(true)) {
            u.set(renderer, "selected", Flag(false))?;
            u.send(renderer, "validateNow", &[])?;
        }
        u.base_set(
            this,
            "scaleform.clik.controls.CoreList",
            "selectedIndex",
            u.get(this, "_newSelectedIndex")?,
        )?;
        if (u.compare(
            u.get(this, "_selectedIndex")?,
            Number(0.0),
            Comparison::Less,
        )) || (u.compare(
            u.get(this, "_selectedIndex")?,
            u.path(this, &["_dataProvider", "length"])?,
            Comparison::GreaterEqual,
        )) {
            return Ok(Undefined);
        }
        renderer = u.send(
            this,
            "getRendererAt",
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "_scrollPosition")?,
            ],
        )?;
        if !renderer.missing() {
            u.set(renderer, "selected", Flag(true))?;
            u.send(renderer, "validateNow", &[])?;
        } else {
            u.send(this, "scrollToIndex", &[u.get(this, "_selectedIndex")?])?;
            renderer = u.send(
                this,
                "getRendererAt",
                &[
                    u.get(this, "_selectedIndex")?,
                    u.get(this, "scrollPosition")?,
                ],
            )?;
            u.set(renderer, "selected", Flag(true))?;
            u.send(renderer, "validateNow", &[])?;
        }
        Ok(Undefined)
    }

    fn refresh_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let items_per_set = Number(u.number(
            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                u.get(this, "_totalRows")?
            } else {
                u.get(this, "_totalColumns")?
            },
        ));
        let number_of_sets = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.path(this, &["_dataProvider", "length"])?)) / (u.number(items_per_set)),
            )],
        )?));
        let max_scroll_position = Number(
            (u.number(number_of_sets))
                - (u.number(
                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                        u.get(this, "_totalColumns")?
                    } else {
                        u.get(this, "_totalRows")?
                    },
                )),
        );
        u.set(
            this,
            "_scrollPosition",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[max_scroll_position, u.get(this, "_scrollPosition")?],
                    )?,
                ],
            )?,
        )?;
        let start_index =
            Number((u.number(u.get(this, "_scrollPosition")?)) * (u.number(items_per_set)));
        let end_index = Number(
            (u.number(u.plus(
                start_index,
                Number(
                    (u.number(u.get(this, "_totalColumns")?))
                        * (u.number(u.get(this, "_totalRows")?)),
                ),
            ))) - (1.0),
        );
        u.set(
            this,
            "selectedIndex",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    u.get(this, "_selectedIndex")?,
                ],
            )?,
        )?;
        u.send(this, "updateSelectedIndex", &[])?;
        u.send(
            u.get(this, "_dataProvider")?,
            "requestItemRange",
            &[start_index, end_index, u.get(this, "populateData")?],
        )?;
        Ok(Undefined)
    }

    fn draw_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let l = Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?) as u32
        ));
        let h = Number(u.number(u.get(this, "rowHeight")?));
        let w = Number(u.number(u.get(this, "columnWidth")?));
        let rx =
            Number(u.number(u.plus(u.get(this, "margin")?, u.path(this, &["padding", "left"])?)));
        let ry =
            Number(u.number(u.plus(u.get(this, "margin")?, u.path(this, &["padding", "top"])?)));
        let data_will_change = Flag(u.truth(u.send(this, "isInvalid", &[u.text("data")])?));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            if u.equals(u.get(this, "direction")?, u.text("horizontal")) {
                u.set(
                    renderer,
                    "y",
                    u.add(&[
                        ry,
                        Number(
                            ((u.number(i)) % (u.number(u.get(this, "_totalRows")?)))
                                * (u.number(h)),
                        ),
                        u.get(this, "margin")?,
                    ]),
                )?;
                u.set(
                    renderer,
                    "x",
                    u.add(&[
                        rx,
                        Number(
                            (f64::from(
                                (u.int(Number(
                                    (u.number(i)) / (u.number(u.get(this, "_totalRows")?)),
                                )))
                                .wrapping_shr(0_i32 as u32),
                            )) * (u.number(w)),
                        ),
                        u.get(this, "margin")?,
                    ]),
                )?;
            } else {
                u.set(
                    renderer,
                    "x",
                    u.add(&[
                        rx,
                        Number(
                            ((u.number(i)) % (u.number(u.get(this, "_totalColumns")?)))
                                * (u.number(w)),
                        ),
                        u.get(this, "margin")?,
                    ]),
                )?;
                u.set(
                    renderer,
                    "y",
                    u.add(&[
                        ry,
                        Number(
                            (f64::from(
                                (u.int(Number(
                                    (u.number(i)) / (u.number(u.get(this, "_totalColumns")?)),
                                )))
                                .wrapping_shr(0_i32 as u32),
                            )) * (u.number(h)),
                        ),
                        u.get(this, "margin")?,
                    ]),
                )?;
            }
            u.set(renderer, "width", w)?;
            u.set(renderer, "height", h)?;
            if !(u.truth(data_will_change)) {
                u.send(renderer, "validateNow", &[])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(this, "drawScrollBar", &[])?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
            u.send(this, "setState", &[u.text("focused"), u.text("default")])?;
        } else {
            u.send(this, "setState", &[u.text("default")])?;
        }
        let renderer = u.send(
            this,
            "getRendererAt",
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "_scrollPosition")?,
            ],
        )?;
        if !renderer.missing() {
            if u.truth(u.get(this, "_noIndex")?) {
                if u.compare(u.get(this, "focused")?, Number(0.0), Comparison::Greater) {
                    u.set(renderer, "displayFocus", Flag(true))?;
                    u.send(renderer, "validateNow", &[])?;
                } else {
                    u.set(renderer, "displayFocus", Flag(false))?;
                    u.send(renderer, "validateNow", &[])?;
                }
            } else {
                u.set(
                    renderer,
                    "displayFocus",
                    Flag(u.compare(u.get(this, "focused")?, Number(0.0), Comparison::Greater)),
                )?;
                u.send(renderer, "validateNow", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn populate_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);

        let mut renderer: Value;
        let mut index: Value;
        let mut list_data: Value;
        let mut v_enable: Value;
        let dl = Number(f64::from(u.int(u.get(data, "length")?) as u32));
        let l = Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?) as u32
        ));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            index = Number(f64::from(u.int(u.plus(
                Number(
                    (u.number(u.get(this, "_scrollPosition")?))
                        * (u.number(
                            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                                u.get(this, "_totalRows")?
                            } else {
                                u.get(this, "_totalColumns")?
                            },
                        )),
                ),
                i,
            )) as u32));
            list_data = u.construct(
                u.class("scaleform.clik.data.ListData")?,
                &[
                    index,
                    u.send(this, "itemToLabel", &[u.at(data, i)?])?,
                    Flag(u.equals(u.get(this, "_selectedIndex")?, index)),
                ],
            )?;
            v_enable = Flag(u.truth(if u.compare(i, dl, Comparison::GreaterEqual) {
                Flag(false)
            } else {
                Flag(true)
            }));
            if !u.equals(u.get(renderer, "enabled")?, v_enable) {
                u.set(renderer, "enabled", v_enable)?;
            }
            u.send(renderer, "setListData", &[list_data])?;
            u.send(renderer, "setData", &[u.at(data, i)?])?;
            u.send(renderer, "validateNow", &[])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn draw_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_autoScrollBar")?)) {
            return Ok(Undefined);
        }
        let sb = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        );
        u.set(sb, "direction", u.get(this, "_direction")?)?;
        if u.equals(u.get(this, "_direction")?, u.text("vertical")) {
            u.set(sb, "rotation", Number(0.0))?;
            u.set(
                sb,
                "x",
                u.plus(
                    Number((u.number(u.get(this, "_width")?)) - (u.number(u.get(sb, "width")?))),
                    u.get(this, "margin")?,
                ),
            )?;
            u.set(sb, "y", u.get(this, "margin")?)?;
            u.set(sb, "height", u.get(this, "availableHeight")?)?;
        } else {
            u.set(sb, "rotation", Number(-90.0))?;
            u.set(sb, "x", u.get(this, "margin")?)?;
            u.set(
                sb,
                "y",
                Number((u.number(u.get(this, "_height")?)) - (u.number(u.get(this, "margin")?))),
            )?;
            u.set(sb, "width", u.get(this, "availableWidth")?)?;
        }
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn update_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scroll_indicator: Value;
        if u.get(this, "_scrollBar")?.missing() {
            return Ok(Undefined);
        }
        let max: Value = if u.equals(u.get(this, "direction")?, u.text("horizontal")) {
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.path(this, &["_dataProvider", "length"])?))
                            / (u.number(u.get(this, "_totalRows")?)),
                    )],
                )?)) - (u.number(u.get(this, "_totalColumns")?)),
            )
        } else {
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.path(this, &["_dataProvider", "length"])?))
                            / (u.number(u.get(this, "_totalColumns")?)),
                    )],
                )?)) - (u.number(u.get(this, "_totalRows")?)),
            )
        };
        if u.is(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        ) {
            scroll_indicator = u.cast(
                u.get(this, "_scrollBar")?,
                u.class("scaleform.clik.controls.ScrollIndicator")?,
            );
            u.send(
                scroll_indicator,
                "setScrollProperties",
                &[
                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                        u.get(this, "_totalColumns")?
                    } else {
                        u.get(this, "_totalRows")?
                    },
                    Number(0.0),
                    max,
                ],
            )?;
        }
        u.set(
            u.get(this, "_scrollBar")?,
            "position",
            u.get(this, "_scrollPosition")?,
        )?;
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn handle_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "scrollPosition",
            u.path(this, &["_scrollBar", "position"])?,
        )?;
        Ok(Undefined)
    }

    fn scroll_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let delta = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(
            this,
            "scrollPosition",
            Number((u.number(u.get(this, "scrollPosition")?)) - (u.number(delta))),
        )?;
        Ok(Undefined)
    }

    fn block_mouse_wheel(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(event, "stopPropagation", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "wrapping", u.text("normal"))?;
        u.set(this, "thumbSizeFactor", Number(1.0))?;
        u.set(this, "externalColumnCount", Number(0.0))?;
        u.set(this, "_totalRows", Number(0.0))?;
        u.set(this, "_margin", Number(0.0))?;
        u.set(this, "_direction", u.text("horizontal"))?;
        u.set(this, "_siWidth", Number(0.0))?;
        u.base_init(this, "scaleform.clik.controls.CoreList", &[])?;
        Ok(Undefined)
    }
}

pub mod tile_list_smooth_r {
    use super::*;
    pub const TILE_LIST_SMOOTH_R: Panel = Panel {
        name: "scaleform.clik.controls.TileListSmoothR",
        base: "scaleform.clik.controls.TileList",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_pow", Kind::Int),
            Field("_delta", Kind::Int),
            Field("_inDrag", Kind::Boolean),
            Field("_softScroll", Kind::Boolean),
            Field("_scrollTarget", Kind::Int),
            Field("_scrollTween", Kind::Boolean),
            Field("_scrollYPadding", Kind::Int),
            Field("_lastDelta", Kind::Int),
            Field("_toMove", Kind::Int),
            Field("_tween", Kind::Reference),
            Field("_draggable", Kind::Boolean),
            Field("_dragX", Kind::Number),
            Field("_dragY", Kind::Number),
            Field("_mask", Kind::Reference),
            Field("extraRow", Kind::Int),
            Write("dataProvider", set_data_provider),
            Read("scrollPosition", get_scroll_position),
            Write("scrollPosition", set_scroll_position),
            Method("refreshData", refresh_data),
            Read("draggable", get_draggable),
            Write("draggable", set_draggable),
            Read("scrollYPadding", get_scroll_y_padding),
            Write("scrollYPadding", set_scroll_y_padding),
            Read("pos", get_pos),
            Write("pos", set_pos),
            Method("getRendererAt", get_renderer_at),
            Write("softScroll", set_soft_scroll),
            Read("softScroll", get_soft_scroll),
            Write("selectedIndex", set_selected_index),
            Method("forceScrollToSelected", force_scroll_to_selected),
            Method("getActualScrollPosition", get_actual_scroll_position),
            Method("scrollToIndex", scroll_to_index),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("updateSelectedIndex", update_selected_index),
            Method("updateScrollBar", update_scroll_bar),
            Method("scrollList", scroll_list),
            Method("drawScrollBar", draw_scroll_bar),
            Method("createScrollBar", create_scroll_bar),
            Method("calculateRendererTotal", calculate_renderer_total),
            Method("goDrag", go_drag),
            Method("stDrag", st_drag),
            Method("handleTrackPress", handle_track_press),
            Method("onSBarDragStart", on_s_bar_drag_start),
            Method("onSBarDragEnd", on_s_bar_drag_end),
            Method("endTween", end_tween),
        ],
        start: None,
        create: Some(build),
    };

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.base_set(
            this,
            "scaleform.clik.controls.TileList",
            "dataProvider",
            value,
        )?;
        if (u.truth(u.get(this, "_scrollTween")?)) && (u.truth(u.get(this, "_tween")?)) {
            u.send(u.get(this, "_tween")?, "reset", &[])?;
            u.set(u.get(this, "_tween")?, "paused", Flag(true))?;
            u.set(this, "_scrollTween", Flag(false))?;
            u.set(this, "scrollPosition", u.get(this, "_scrollTarget")?)?;
        }
        Ok(Undefined)
    }

    fn get_scroll_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_scrollPosition")?)))
    }

    fn set_scroll_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));

        let mut i: Value;
        let mut renderer: Value;

        u.set(
            this,
            "_delta",
            Number((u.number(value)) % (u.number(u.get(this, "_pow")?))),
        )?;
        let per_line = Number(u.number(
            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                u.get(this, "_totalRows")?
            } else {
                u.get(this, "_totalColumns")?
            },
        ));
        let line_count = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.path(this, &["_dataProvider", "length"])?)) / (u.number(per_line)),
            )],
        )?));
        let max_scroll = Number(
            (u.number(line_count))
                - (u.number(
                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                        u.get(this, "_totalColumns")?
                    } else {
                        Number(
                            ((u.number(u.get(this, "_totalRows")?)) - (1.0))
                                - (u.number(u.get(this, "extraRow")?)),
                        )
                    },
                )),
        );
        if (u.equals(
            value,
            Number((u.number(max_scroll)) * (u.number(u.get(this, "_pow")?))),
        )) && (!u.equals(value, Number(0.0)))
        {
            u.set(this, "_delta", u.get(this, "_pow")?)?;
        }
        let line_index = Number(f64::from(u.int(Number(f64::from(
            u.int(Number((u.number(value)) / (u.number(u.get(this, "_pow")?)))),
        )))));
        if (!u.equals(
            value,
            Number((u.number(max_scroll)) * (u.number(u.get(this, "_pow")?))),
        )) && (!u.equals(u.get(this, "_lastDelta")?, max_scroll))
        {
            if u.compare(
                Number((u.number(line_index)) - (u.number(u.get(this, "_lastDelta")?))),
                Number(1.0),
                Comparison::GreaterEqual,
            ) {
                i = Number(0.0);

                while u.compare(i, u.get(this, "_toMove")?, Comparison::Less) {
                    u.iteration()?;
                    renderer = u.send(this, "getRendererAt", &[Number(0.0)])?;
                    u.send(u.get(this, "_renderers")?, "shift", &[])?;
                    u.send(u.get(this, "_renderers")?, "push", &[renderer])?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            } else if u.compare(
                Number((u.number(line_index)) - (u.number(u.get(this, "_lastDelta")?))),
                Number(-1.0),
                Comparison::LessEqual,
            ) {
                i = Number(0.0);

                while u.compare(i, u.get(this, "_toMove")?, Comparison::Less) {
                    u.iteration()?;
                    renderer = u.send(
                        this,
                        "getRendererAt",
                        &[Number(
                            (u.number(u.path(this, &["_renderers", "length"])?)) - (1.0),
                        )],
                    )?;
                    u.send(u.get(this, "_renderers")?, "unshift", &[renderer])?;
                    u.send(u.get(this, "_renderers")?, "pop", &[])?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
        }
        u.set(this, "_lastDelta", line_index)?;
        _ = Number(u.number(u.get(this, "_scrollPosition")?));
        _ = Number(f64::from(u.int(u.path(this, &["_renderers", "length"])?)));
        i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            if u.equals(u.get(this, "_direction")?, u.text("vertical")) {
                u.set(
                    renderer,
                    "y",
                    Number(
                        (u.number(
                            u.plus(
                                Number(
                                    (f64::from(
                                        (u.int(Number(
                                            (u.number(i))
                                                / (u.number(u.get(this, "_totalColumns")?)),
                                        )))
                                        .wrapping_shr(0_i32 as u32),
                                    )) * (u.number(u.get(this, "rowHeight")?)),
                                ),
                                u.get(this, "margin")?,
                            ),
                        )) - (((u.number(u.get(this, "_rowHeight")?))
                            / (u.number(u.get(this, "_pow")?)))
                            * (u.number(u.get(this, "_delta")?))),
                    ),
                )?;
            } else {
                u.set(
                    renderer,
                    "x",
                    Number(
                        (u.number(
                            u.plus(
                                Number(
                                    (f64::from(
                                        (u.int(Number(
                                            (u.number(i)) / (u.number(u.get(this, "_totalRows")?)),
                                        )))
                                        .wrapping_shr(0_i32 as u32),
                                    )) * (u.number(u.get(this, "columnWidth")?)),
                                ),
                                u.get(this, "margin")?,
                            ),
                        )) - (((u.number(u.get(this, "_columnWidth")?))
                            / (u.number(u.get(this, "_pow")?)))
                            * (u.number(u.get(this, "_delta")?))),
                    ),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        value = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        max_scroll,
                        Number(f64::from(u.int(Number(
                            (u.number(value)) / (u.number(u.get(this, "_pow")?)),
                        )))),
                    ],
                )?,
            ],
        )?));
        if u.equals(u.get(this, "_scrollPosition")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_scrollPosition", value)?;
        if !(u.truth(u.get(this, "_scrollTween")?)) {
            u.set(
                this,
                "_scrollTarget",
                Number(
                    (u.number(u.get(this, "_scrollPosition")?)) * (u.number(u.get(this, "_pow")?)),
                ),
            )?;
        }
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn refresh_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let per_line = Number(u.number(
            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                u.get(this, "_totalRows")?
            } else {
                u.get(this, "_totalColumns")?
            },
        ));
        let line_count = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.path(this, &["_dataProvider", "length"])?)) / (u.number(per_line)),
            )],
        )?));
        let max_scroll = Number(
            (u.number(line_count))
                - (u.number(
                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                        u.get(this, "_totalColumns")?
                    } else {
                        Number(
                            (u.number(u.get(this, "_totalRows")?))
                                - (u.number(u.get(this, "extraRow")?)),
                        )
                    },
                )),
        );
        u.set(
            this,
            "_scrollPosition",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[max_scroll, u.get(this, "_scrollPosition")?],
                    )?,
                ],
            )?,
        )?;
        let start_index =
            Number((u.number(u.get(this, "_scrollPosition")?)) * (u.number(per_line)));
        let end_index = Number(
            (u.number(u.plus(
                start_index,
                Number(
                    (u.number(u.get(this, "_totalColumns")?))
                        * (u.number(u.get(this, "_totalRows")?)),
                ),
            ))) - (1.0),
        );
        u.set(
            this,
            "selectedIndex",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                    u.get(this, "_selectedIndex")?,
                ],
            )?,
        )?;
        u.send(this, "updateSelectedIndex", &[])?;
        u.send(
            u.get(this, "_dataProvider")?,
            "requestItemRange",
            &[start_index, end_index, u.get(this, "populateData")?],
        )?;
        if (u.equals(u.get(this, "_scrollPosition")?, max_scroll))
            && (u.truth(u.get(this, "scrollBar")?))
        {
            u.set(
                this,
                "scrollPosition",
                u.get(
                    u.cast(
                        u.get(this, "scrollBar")?,
                        u.class("scaleform.clik.controls.ScrollBar")?,
                    ),
                    "position",
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn get_draggable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_draggable")?)))
    }

    fn set_draggable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(value) {
            if !(u.truth(u.get(this, "_draggable")?)) {
                u.send(
                    this,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "stDrag")?,
                    ],
                )?;
            }
        } else if u.truth(u.get(this, "_draggable")?) {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "stDrag")?,
                ],
            )?;
        }
        u.set(this, "_draggable", value)?;
        Ok(Undefined)
    }

    fn get_scroll_y_padding(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_scrollYPadding")?))))
    }

    fn set_scroll_y_padding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "_scrollYPadding", value)?;
        Ok(Undefined)
    }

    fn get_pos(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.plus(
            Number((u.number(u.get(this, "_scrollPosition")?)) * (u.number(u.get(this, "_pow")?))),
            u.get(this, "_delta")?,
        ))))
    }

    fn set_pos(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "scrollPosition", value)?;
        Ok(Undefined)
    }

    fn get_renderer_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let offset = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))),
        ));

        if u.get(this, "_renderers")?.missing() {
            return Ok(Null);
        }
        let renderer_index = Number(f64::from(u.int(Number(
            (u.number(item_index))
                - ((u.number(offset))
                    * (u.number(
                        if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                            u.get(this, "_totalRows")?
                        } else {
                            u.get(this, "_totalColumns")?
                        },
                    ))),
        )) as u32));
        if u.compare(
            renderer_index,
            u.path(this, &["_renderers", "length"])?,
            Comparison::GreaterEqual,
        ) {
            return Ok(Null);
        }
        Ok(u.cast(
            u.at(u.get(this, "_renderers")?, renderer_index)?,
            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
        ))
    }

    fn set_soft_scroll(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_softScroll", value)?;
        Ok(Undefined)
    }

    fn get_soft_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_softScroll")?)))
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        if (u.equals(value, u.get(this, "_selectedIndex")?))
            || (u.equals(value, u.get(this, "_newSelectedIndex")?))
        {
            return Ok(Undefined);
        }
        u.set(this, "_newSelectedIndex", value)?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        Ok(Undefined)
    }

    fn force_scroll_to_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if u.equals(u.get(this, "_totalRenderers")?, Number(0.0)) {
            return Ok(Undefined);
        }
        u.set(this, "_newSelectedIndex", item_index)?;
        let per_line = Number(u.number(
            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                u.get(this, "_totalRows")?
            } else {
                u.get(this, "_totalColumns")?
            },
        ));
        let first_visible =
            Number((u.number(u.get(this, "_scrollPosition")?)) * (u.number(per_line)));

        if (u.compare(item_index, first_visible, Comparison::GreaterEqual))
            && (u.compare(
                item_index,
                u.plus(
                    first_visible,
                    Number(
                        (u.number(u.get(this, "_totalRows")?))
                            * (u.number(u.get(this, "_totalColumns")?)),
                    ),
                ),
                Comparison::Less,
            ))
            || (u.compare(item_index, first_visible, Comparison::Less))
        {
            u.set(
                this,
                "scrollPosition",
                Number(
                    (f64::from(
                        (u.int(Number((u.number(item_index)) / (u.number(per_line)))))
                            .wrapping_shr(0_i32 as u32),
                    )) * (u.number(u.get(this, "_pow")?)),
                ),
            )?;
        } else {
            u.set(
                this,
                "scrollPosition",
                Number(
                    (u.number(u.get(this, "_pow")?))
                        * (u.number(u.plus(
                            Number(
                                (u.number(u.send(
                                    u.class("Math")?,
                                    "floor",
                                    &[Number((u.number(item_index)) / (u.number(per_line)))],
                                )?)) - (u.number(
                                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                                        u.get(this, "_totalColumns")?
                                    } else {
                                        u.get(this, "_totalRows")?
                                    },
                                )),
                            ),
                            Number(1.0),
                        ))),
                ),
            )?;
        }
        u.send(this, "validateNow", &[])?;
        u.send(this, "updateSelectedIndex", &[])?;
        Ok(Undefined)
    }

    fn get_actual_scroll_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let per_line = Number(u.number(
            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                u.get(this, "_totalRows")?
            } else {
                u.get(this, "_totalColumns")?
            },
        ));
        let line_count = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.path(this, &["_dataProvider", "length"])?)) / (u.number(per_line)),
            )],
        )?));
        let max_scroll = Number(
            (u.number(line_count))
                - (u.number(
                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                        u.get(this, "_totalColumns")?
                    } else {
                        Number(
                            (u.number(u.get(this, "_totalRows")?))
                                - (u.number(u.get(this, "extraRow")?)),
                        )
                    },
                )),
        );
        let position = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[max_scroll, u.get(this, "_scrollPosition")?],
                )?,
            ],
        )?));
        Ok(Number(u.number(position)))
    }

    fn scroll_to_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if u.equals(u.get(this, "_totalRenderers")?, Number(0.0)) {
            return Ok(Undefined);
        }
        let per_line = Number(u.number(
            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                u.get(this, "_totalRows")?
            } else {
                u.get(this, "_totalColumns")?
            },
        ));
        let first_visible =
            Number((u.number(u.get(this, "_scrollPosition")?)) * (u.number(per_line)));
        if (u.compare(item_index, first_visible, Comparison::GreaterEqual))
            && (u.compare(
                item_index,
                u.plus(
                    first_visible,
                    Number(
                        (u.number(u.get(this, "_totalRows")?))
                            * (u.number(u.get(this, "_totalColumns")?)),
                    ),
                ),
                Comparison::Less,
            ))
        {
            if u.truth(u.get(this, "_softScroll")?) {
                u.set(
                    this,
                    "_scrollTarget",
                    Number(
                        (f64::from(
                            (u.int(Number((u.number(item_index)) / (u.number(per_line)))))
                                .wrapping_shr(0_i32 as u32),
                        )) * (u.number(u.get(this, "_pow")?)),
                    ),
                )?;
                u.send(this, "scrollList", &[Number(0.0)])?;
            } else if u.truth(u.get(this, "_scrollBar")?) {
                u.set(
                    u.get(this, "scrollBar")?,
                    "position",
                    Number(
                        (f64::from(
                            (u.int(Number((u.number(item_index)) / (u.number(per_line)))))
                                .wrapping_shr(0_i32 as u32),
                        )) * (u.number(u.get(this, "_pow")?)),
                    ),
                )?;
            } else {
                u.set(
                    this,
                    "scrollPosition",
                    Number(
                        (f64::from(
                            (u.int(Number((u.number(item_index)) / (u.number(per_line)))))
                                .wrapping_shr(0_i32 as u32),
                        )) * (u.number(u.get(this, "_pow")?)),
                    ),
                )?;
            }
        } else if u.compare(item_index, first_visible, Comparison::Less) {
            if u.truth(u.get(this, "_softScroll")?) {
                u.set(
                    this,
                    "_scrollTarget",
                    Number(
                        (f64::from(
                            (u.int(Number((u.number(item_index)) / (u.number(per_line)))))
                                .wrapping_shr(0_i32 as u32),
                        )) * (u.number(u.get(this, "_pow")?)),
                    ),
                )?;
                u.send(this, "scrollList", &[Number(0.0)])?;
            } else if u.truth(u.get(this, "_scrollBar")?) {
                u.set(
                    u.get(this, "_scrollBar")?,
                    "position",
                    Number(
                        (f64::from(
                            (u.int(Number((u.number(item_index)) / (u.number(per_line)))))
                                .wrapping_shr(0_i32 as u32),
                        )) * (u.number(u.get(this, "_pow")?)),
                    ),
                )?;
            } else {
                u.set(
                    this,
                    "scrollPosition",
                    Number(
                        (f64::from(
                            (u.int(Number((u.number(item_index)) / (u.number(per_line)))))
                                .wrapping_shr(0_i32 as u32),
                        )) * (u.number(u.get(this, "_pow")?)),
                    ),
                )?;
            }
        } else if u.truth(u.get(this, "_softScroll")?) {
            u.set(
                this,
                "_scrollTarget",
                Number(
                    (u.number(u.get(this, "_pow")?))
                        * (u.number(u.plus(
                            Number(
                                (u.number(u.send(
                                    u.class("Math")?,
                                    "floor",
                                    &[Number((u.number(item_index)) / (u.number(per_line)))],
                                )?)) - (u.number(
                                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                                        u.get(this, "_totalColumns")?
                                    } else {
                                        u.get(this, "_totalRows")?
                                    },
                                )),
                            ),
                            Number(1.0),
                        ))),
                ),
            )?;
            u.send(this, "scrollList", &[Number(0.0)])?;
        } else if u.truth(u.get(this, "_scrollBar")?) {
            u.set(
                u.get(this, "_scrollBar")?,
                "position",
                Number(
                    (u.number(u.get(this, "_pow")?))
                        * (u.number(u.plus(
                            Number(
                                (u.number(u.send(
                                    u.class("Math")?,
                                    "floor",
                                    &[Number((u.number(item_index)) / (u.number(per_line)))],
                                )?)) - (u.number(
                                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                                        u.get(this, "_totalColumns")?
                                    } else {
                                        u.get(this, "_totalRows")?
                                    },
                                )),
                            ),
                            Number(1.0),
                        ))),
                ),
            )?;
        } else {
            u.set(
                this,
                "scrollPosition",
                Number(
                    (u.number(u.get(this, "_pow")?))
                        * (u.number(u.plus(
                            Number(
                                (u.number(u.send(
                                    u.class("Math")?,
                                    "floor",
                                    &[Number((u.number(item_index)) / (u.number(per_line)))],
                                )?)) - (u.number(
                                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                                        u.get(this, "_totalColumns")?
                                    } else {
                                        u.get(this, "_totalRows")?
                                    },
                                )),
                            ),
                            Number(1.0),
                        ))),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mask_height: Value;
        if (u.truth(u.send(this, "isInvalid", &[u.text("scrollBar")])?))
            || (u.truth(u.send(this, "isInvalid", &[u.text("size")])?))
        {
            u.send(u.path(this, &["_mask", "graphics"])?, "clear", &[])?;
            u.send(
                u.path(this, &["_mask", "graphics"])?,
                "beginFill",
                &[Number(0.0), Number(0.2)],
            )?;
            if (u.equals(u.get(this, "height")?, Number(0.0)))
                || (u.equals(u.get(this, "scaleY")?, Number(0.0)))
            {
                mask_height = Number(0.0);
            } else {
                mask_height =
                    Number((u.number(u.get(this, "height")?)) / (u.number(u.get(this, "scaleY")?)));
            }
            u.send(
                u.path(this, &["_mask", "graphics"])?,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    Number((u.number(u.get(this, "width")?)) / (u.number(u.get(this, "scaleX")?))),
                    mask_height,
                ],
            )?;
            u.send(u.path(this, &["_mask", "graphics"])?, "endFill", &[])?;
            u.set(u.get(this, "_mask")?, "mouseChildren", Flag(false))?;
            u.set(u.get(this, "_mask")?, "mouseEnabled", Flag(false))?;
            if !u.equals(u.get(this, "mask")?, u.get(this, "_mask")?) {
                u.set(this, "mask", u.get(this, "_mask")?)?;
                u.send(this, "addChild", &[u.get(this, "_mask")?])?;
            }
        }
        u.base_send(this, "scaleform.clik.controls.TileList", "draw", &[])?;
        if (u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
            && (!u.equals(u.get(this, "_selectedIndex")?, Number(-1.0)))
        {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ListEvent")?,
                    &[
                        u.text("listIndexChange"),
                        Flag(true),
                        Flag(false),
                        u.get(this, "_selectedIndex")?,
                        Number(-1.0),
                        Number(-1.0),
                        u.send(this, "getRendererAt", &[u.get(this, "_selectedIndex")?])?,
                        u.at(u.get(this, "dataProvider")?, u.get(this, "_selectedIndex")?)?,
                    ],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_focused")?)) || (u.truth(u.get(this, "_displayFocus")?)) {
            u.send(this, "setState", &[u.text("focused"), u.text("default")])?;
        } else {
            u.send(this, "setState", &[u.text("default")])?;
        }
        let max_scroll = Number(u.number(u.plus(
            Number(1.0),
            u.send(
                u.class("Math")?,
                "ceil",
                &[Number(
                    ((u.number(u.path(this, &["_dataProvider", "length"])?))
                        - (((u.number(u.get(this, "_totalRows")?))
                            - (u.number(u.get(this, "extraRow")?)))
                            * (u.number(u.get(this, "_totalColumns")?))))
                        / (u.number(
                            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                                Number(
                                    (u.number(u.get(this, "_totalRows")?))
                                        - (u.number(u.get(this, "extraRow")?)),
                                )
                            } else {
                                u.get(this, "_totalColumns")?
                            },
                        )),
                )],
            )?,
        )));
        let offset = Number(u.number(
            if (u.equals(u.get(this, "_scrollPosition")?, max_scroll)) && (u.truth(max_scroll)) {
                Number((u.number(u.get(this, "_scrollPosition")?)) - (1.0))
            } else {
                u.get(this, "_scrollPosition")?
            },
        ));
        let renderer = u.send(
            this,
            "getRendererAt",
            &[u.get(this, "_selectedIndex")?, offset],
        )?;
        if !renderer.missing() {
            if u.truth(u.get(this, "_noIndex")?) {
                if u.compare(u.get(this, "focused")?, Number(0.0), Comparison::Greater) {
                    u.set(renderer, "displayFocus", Flag(true))?;
                    u.send(renderer, "validateNow", &[])?;
                } else {
                    u.set(renderer, "displayFocus", Flag(false))?;
                    u.send(renderer, "validateNow", &[])?;
                }
            } else {
                u.set(
                    renderer,
                    "displayFocus",
                    Flag(u.compare(u.get(this, "focused")?, Number(0.0), Comparison::Greater)),
                )?;
                u.send(renderer, "validateNow", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn update_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let past_end: Value;
        let target_index: Value;
        let item_pos: Value;
        let visible_rows: Value;
        let visible_extent: Value;
        let target_row: Value;
        if u.equals(
            u.get(this, "_selectedIndex")?,
            u.get(this, "_newSelectedIndex")?,
        ) {
            return Ok(Undefined);
        }
        if u.equals(u.get(this, "_totalRenderers")?, Number(0.0)) {
            return Ok(Undefined);
        }
        let old_index = Number(f64::from(u.int(u.get(this, "_selectedIndex")?)));
        let max_scroll = Number(u.number(u.plus(
            Number(1.0),
            u.send(
                u.class("Math")?,
                "ceil",
                &[Number(
                    ((u.number(u.path(this, &["_dataProvider", "length"])?))
                        - (((u.number(u.get(this, "_totalRows")?))
                            - (u.number(u.get(this, "extraRow")?)))
                            * (u.number(u.get(this, "_totalColumns")?))))
                        / (u.number(
                            if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                                Number(
                                    (u.number(u.get(this, "_totalRows")?))
                                        - (u.number(u.get(this, "extraRow")?)),
                                )
                            } else {
                                u.get(this, "_totalColumns")?
                            },
                        )),
                )],
            )?,
        )));
        let offset = Number(u.number(
            if (u.equals(u.get(this, "_scrollPosition")?, max_scroll)) && (u.truth(max_scroll)) {
                Number((u.number(u.get(this, "_scrollPosition")?)) - (1.0))
            } else {
                u.get(this, "_scrollPosition")?
            },
        ));
        let mut renderer = u.send(
            this,
            "getRendererAt",
            &[u.get(this, "_selectedIndex")?, offset],
        )?;
        if !renderer.missing() {
            u.set(renderer, "selected", Flag(false))?;
            u.send(renderer, "validateNow", &[])?;
        }
        if !u.equals(
            u.get(this, "_selectedIndex")?,
            u.get(this, "_newSelectedIndex")?,
        ) {
            u.set(this, "_selectedIndex", u.get(this, "_newSelectedIndex")?)?;
            u.send(this, "invalidateSelectedIndex", &[])?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ListEvent")?,
                    &[
                        u.text("listIndexChange"),
                        Flag(true),
                        Flag(false),
                        u.get(this, "_selectedIndex")?,
                        Number(-1.0),
                        Number(-1.0),
                        u.send(this, "getRendererAt", &[u.get(this, "_selectedIndex")?])?,
                        u.at(u.get(this, "dataProvider")?, u.get(this, "_selectedIndex")?)?,
                    ],
                )?],
            )?;
        }
        if (u.compare(
            u.get(this, "_selectedIndex")?,
            Number(0.0),
            Comparison::Less,
        )) || (u.compare(
            u.get(this, "_selectedIndex")?,
            u.path(this, &["_dataProvider", "length"])?,
            Comparison::GreaterEqual,
        )) {
            return Ok(Undefined);
        }
        renderer = u.send(
            this,
            "getRendererAt",
            &[u.get(this, "_selectedIndex")?, offset],
        )?;
        if !renderer.missing() {
            if u.equals(u.get(this, "direction")?, u.text("vertical")) {
                past_end = Flag(u.compare(
                    u.plus(u.get(renderer, "y")?, u.get(this, "rowHeight")?),
                    Number(
                        ((((u.number(u.get(this, "rowCount")?))
                            / (u.number(u.get(this, "columnCount")?)))
                            - (1.0))
                            - (u.number(u.get(this, "extraRow")?)))
                            * (u.number(u.get(this, "rowHeight")?)),
                    ),
                    Comparison::Greater,
                ));
            } else {
                past_end = Flag(u.compare(
                    u.plus(u.get(renderer, "x")?, u.get(this, "columnWidth")?),
                    Number(
                        ((u.number(u.get(this, "columnCount")?)) - (1.0))
                            * (u.number(u.get(this, "columnWidth")?)),
                    ),
                    Comparison::Greater,
                ));
            }
            if u.truth(past_end) {
                if u.truth(u.get(this, "_tween")?) {
                    u.set(u.get(this, "_tween")?, "paused", Flag(true))?;
                }
                target_index = Number(f64::from(u.int(Number(
                    (u.number(u.get(this, "_selectedIndex")?))
                        - ((u.number(u.path(this, &["_renderers", "length"])?))
                            - ((u.number(u.get(this, "_toMove")?))
                                * (u.number(u.plus(Number(2.0), u.get(this, "extraRow")?))))),
                ))));
                u.set(
                    this,
                    "_scrollTarget",
                    Number((u.number(target_index)) * (u.number(u.get(this, "_pow")?))),
                )?;
                u.send(this, "scrollToIndex", &[target_index])?;
            } else if (u.compare(u.get(renderer, "y")?, Number(0.0), Comparison::Less))
                || (u.compare(u.get(renderer, "x")?, Number(0.0), Comparison::Less))
            {
                u.send(this, "scrollToIndex", &[u.get(this, "_selectedIndex")?])?;
            }
            u.set(renderer, "selected", Flag(true))?;
            u.send(renderer, "validateNow", &[])?;
        } else {
            if u.equals(u.get(this, "direction")?, u.text("vertical")) {
                visible_rows = Number(f64::from(u.int(Number(
                    (u.number(u.get(this, "rowCount")?)) / (u.number(u.get(this, "columnCount")?)),
                ))));
                visible_extent = Number(f64::from(u.int(Number(
                    (((u.number(visible_rows)) - (1.0)) - (u.number(u.get(this, "extraRow")?)))
                        * (u.number(u.get(this, "rowHeight")?)),
                ))));
                target_row = Number(f64::from(u.int(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.get(this, "_selectedIndex")?))
                            / (((u.number(visible_rows)) - (1.0))
                                - (u.number(u.get(this, "extraRow")?))),
                    )],
                )?)));
                item_pos = Number(f64::from(u.int(Number(
                    ((u.number(target_row)) - (u.number(offset)))
                        * (u.number(u.get(this, "rowHeight")?)),
                ))));
                past_end = Flag(u.compare(item_pos, visible_extent, Comparison::Greater));
            } else {
                item_pos = Number(f64::from(u.int(Number(
                    ((u.number(u.plus(
                        Number(
                            (u.number(u.get(this, "_selectedIndex")?))
                                / (u.number(u.get(this, "columnCount")?)),
                        ),
                        offset,
                    ))) - (u.number(u.get(this, "columnCount")?)))
                        * (u.number(u.get(this, "rowHeight")?)),
                ))));
                past_end = Flag(u.compare(
                    item_pos,
                    Number(
                        ((u.number(u.get(this, "columnCount")?)) - (1.0))
                            * (u.number(u.get(this, "columnWidth")?)),
                    ),
                    Comparison::Greater,
                ));
            }
            if u.truth(past_end) {
                if u.truth(u.get(this, "_tween")?) {
                    u.set(u.get(this, "_tween")?, "paused", Flag(true))?;
                }
                target_index = Number(f64::from(u.int(u.plus(
                    u.get(this, "_selectedIndex")?,
                    Number(
                        (u.number(u.get(this, "_toMove")?))
                            * (u.number(u.plus(Number(1.0), u.get(this, "extraRow")?))),
                    ),
                ))));
                u.set(
                    this,
                    "_scrollTarget",
                    Number((u.number(target_index)) * (u.number(u.get(this, "_pow")?))),
                )?;
                u.send(this, "scrollToIndex", &[target_index])?;
            } else if u.compare(old_index, u.get(this, "_selectedIndex")?, Comparison::Less) {
                u.send(
                    this,
                    "scrollToIndex",
                    &[u.plus(u.get(this, "_selectedIndex")?, Number(1.0))],
                )?;
            } else {
                u.send(this, "scrollToIndex", &[u.get(this, "_selectedIndex")?])?;
            }
            if u.truth(renderer) {
                renderer = u.send(
                    this,
                    "getRendererAt",
                    &[u.get(this, "_selectedIndex")?, offset],
                )?;
                u.set(renderer, "selected", Flag(true))?;
                u.send(renderer, "validateNow", &[])?;
            }
        }
        if (u.truth(u.get(this, "_scrollBar")?))
            && (u.equals(u.path(this, &["_scrollBar", "enabled"])?, Flag(false)))
        {
            u.send(this, "scrollToIndex", &[Number(0.0)])?;
        }
        Ok(Undefined)
    }

    fn update_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let indicator: Value;
        if u.get(this, "_scrollBar")?.missing() {
            return Ok(Undefined);
        }
        let max_scroll: Value = if u.equals(u.get(this, "direction")?, u.text("horizontal")) {
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.path(this, &["_dataProvider", "length"])?))
                            / (u.number(u.get(this, "_totalRows")?)),
                    )],
                )?)) - (u.number(u.get(this, "_totalColumns")?)),
            )
        } else {
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.path(this, &["_dataProvider", "length"])?))
                            / (u.number(u.get(this, "_totalColumns")?)),
                    )],
                )?)) - ((u.number(u.get(this, "_totalRows")?))
                    - (u.number(u.get(this, "extraRow")?))),
            )
        };
        if u.is(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        ) {
            indicator = u.cast(
                u.get(this, "_scrollBar")?,
                u.class("scaleform.clik.controls.ScrollIndicator")?,
            );
            u.set(
                u.cast(
                    u.get(this, "_scrollBar")?,
                    u.class("scaleform.clik.controls.ScrollBar")?,
                ),
                "trackScrollPageSize",
                u.get(this, "_pow")?,
            )?;
            u.send(
                indicator,
                "setScrollProperties",
                &[
                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                        Number(
                            (u.number(u.get(this, "_totalColumns")?))
                                * (u.number(u.get(this, "_pow")?)),
                        )
                    } else {
                        Number(
                            (u.number(u.get(this, "_totalRows")?))
                                * (u.number(u.get(this, "_pow")?)),
                        )
                    },
                    Number(0.0),
                    Number(
                        (u.number(u.plus(max_scroll, Number(1.0))))
                            * (u.number(u.get(this, "_pow")?)),
                    ),
                    u.get(this, "_pow")?,
                ],
            )?;
        }
        if u.compare(max_scroll, Number(0.0), Comparison::Less) {
            u.set(this, "_lastDelta", Number(0.0))?;
            u.set(u.get(this, "_scrollBar")?, "position", Number(0.0))?;
        } else if u.compare(
            Number((u.number(u.plus(max_scroll, Number(1.0)))) * (u.number(u.get(this, "_pow")?))),
            u.path(this, &["_scrollBar", "position"])?,
            Comparison::Less,
        ) {
            u.set(
                this,
                "scrollPosition",
                Number(
                    (u.number(u.plus(max_scroll, Number(1.0)))) * (u.number(u.get(this, "_pow")?)),
                ),
            )?;
            u.set(
                u.get(this, "_scrollBar")?,
                "position",
                Number(
                    (u.number(u.plus(max_scroll, Number(1.0)))) * (u.number(u.get(this, "_pow")?)),
                ),
            )?;
        }
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn scroll_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let delta = Number(f64::from(u.int(Value::arg(args, 0))));

        let max_target = Number(
            (u.number(u.get(this, "_pow")?))
                * (u.number(u.plus(
                    Number(1.0),
                    u.send(
                        u.class("Math")?,
                        "ceil",
                        &[Number(
                            ((u.number(u.path(this, &["_dataProvider", "length"])?))
                                - (((u.number(u.get(this, "_totalRows")?))
                                    - (u.number(u.get(this, "extraRow")?)))
                                    * (u.number(u.get(this, "_totalColumns")?))))
                                / (u.number(
                                    if u.equals(u.get(this, "_direction")?, u.text("horizontal")) {
                                        Number(
                                            (u.number(u.get(this, "_totalRows")?))
                                                - (u.number(u.get(this, "extraRow")?)),
                                        )
                                    } else {
                                        u.get(this, "_totalColumns")?
                                    },
                                )),
                        )],
                    )?,
                ))),
        );
        if ((u.truth(u.get(this, "_scrollBar")?))
            && (u.truth(u.path(this, &["_scrollBar", "enabled"])?)))
            || (!(u.truth(u.get(this, "_scrollBarValue")?)))
        {
            u.set(
                this,
                "_scrollTarget",
                Number(
                    (u.number(u.get(this, "_scrollTarget")?))
                        - ((u.number(delta)) * (u.number(u.get(this, "_pow")?))),
                ),
            )?;
        } else if u.truth(u.get(this, "_scrollBarValue")?) {
            u.set(this, "_scrollTarget", Number(0.0))?;
        }
        if u.compare(
            u.get(this, "_scrollTarget")?,
            max_target,
            Comparison::Greater,
        ) {
            u.set(this, "_scrollTarget", max_target)?;
        }
        if u.compare(u.get(this, "_scrollTarget")?, Number(0.0), Comparison::Less) {
            u.set(this, "_scrollTarget", Number(0.0))?;
        }
        if u.truth(u.get(this, "_scrollBar")?) {
            if !(u.truth(u.get(this, "_tween")?)) {
                u.set(this, "_scrollTween", Flag(true))?;
                u.set(
                    this,
                    "_tween",
                    u.construct(
                        u.class("scaleform.clik.motion.Tween")?,
                        &[
                            Number(500.0),
                            u.get(this, "_scrollBar")?,
                            u.record(&[("position", u.get(this, "_scrollTarget")?)]),
                            u.record(&[
                                (
                                    "ease",
                                    u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
                                ),
                                ("onComplete", u.get(this, "endTween")?),
                            ]),
                        ],
                    )?,
                )?;
            } else {
                u.send(u.get(this, "_tween")?, "reset", &[])?;
                u.set(u.get(this, "_tween")?, "paused", Flag(false))?;
                u.set(this, "_scrollTween", Flag(true))?;
                u.set(
                    u.get(this, "_tween")?,
                    "props",
                    u.record(&[("position", u.get(this, "_scrollTarget")?)]),
                )?;
            }
        } else if !(u.truth(u.get(this, "_tween")?)) {
            u.set(this, "_scrollTween", Flag(true))?;
            u.set(
                this,
                "_tween",
                u.construct(
                    u.class("scaleform.clik.motion.Tween")?,
                    &[
                        Number(250.0),
                        this,
                        u.record(&[("pos", u.get(this, "_scrollTarget")?)]),
                        u.record(&[("onComplete", u.get(this, "endTween")?)]),
                    ],
                )?,
            )?;
        } else {
            if u.equals(delta, Number(0.0)) {
                if u.equals(u.get(this, "_direction")?, u.text("vertical")) {
                    u.set(
                        u.get(this, "_tween")?,
                        "duration",
                        u.send(
                            u.class("Math")?,
                            "min",
                            &[
                                Number(250.0),
                                Number(
                                    (250.0)
                                        * (((u.number(u.get(this, "_pow")?))
                                            * (u.number(u.send(
                                                u.class("Math")?,
                                                "abs",
                                                &[Number(
                                                    (u.number(u.get(this, "pos")?))
                                                        - (u.number(u.get(this, "_scrollTarget")?)),
                                                )],
                                            )?)))
                                            / (u.number(u.get(this, "_rowHeight")?))),
                                ),
                            ],
                        )?,
                    )?;
                } else {
                    u.set(
                        u.get(this, "_tween")?,
                        "duration",
                        u.send(
                            u.class("Math")?,
                            "min",
                            &[
                                Number(250.0),
                                Number(
                                    (250.0)
                                        * (((u.number(u.get(this, "_pow")?))
                                            * (u.number(u.send(
                                                u.class("Math")?,
                                                "abs",
                                                &[Number(
                                                    (u.number(u.get(this, "pos")?))
                                                        - (u.number(u.get(this, "_scrollTarget")?)),
                                                )],
                                            )?)))
                                            / (u.number(u.get(this, "_columnWidth")?))),
                                ),
                            ],
                        )?,
                    )?;
                }
            } else {
                u.set(u.get(this, "_tween")?, "duration", Number(250.0))?;
            }
            u.send(u.get(this, "_tween")?, "reset", &[])?;
            u.set(u.get(this, "_tween")?, "paused", Flag(false))?;
            u.set(this, "_scrollTween", Flag(true))?;
            u.set(
                u.get(this, "_tween")?,
                "props",
                u.record(&[("pos", u.get(this, "_scrollTarget")?)]),
            )?;
        }
        Ok(Undefined)
    }

    fn draw_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let bar_height: Value;
        if !(u.truth(u.get(this, "_autoScrollBar")?)) {
            return Ok(Undefined);
        }
        let indicator = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        );
        u.set(indicator, "direction", u.get(this, "_direction")?)?;
        if u.equals(u.get(this, "_direction")?, u.text("vertical")) {
            u.set(indicator, "rotation", Number(0.0))?;
            u.set(
                indicator,
                "x",
                u.plus(
                    Number(
                        (u.number(u.get(this, "_width")?)) - (u.number(u.get(indicator, "width")?)),
                    ),
                    u.get(this, "margin")?,
                ),
            )?;
            u.set(indicator, "y", u.get(this, "margin")?)?;
            bar_height = Number(u.number(u.get(this, "availableHeight")?));
            u.set(indicator, "height", bar_height)?;
        } else {
            u.set(indicator, "rotation", Number(-90.0))?;
            u.set(indicator, "x", u.get(this, "margin")?)?;
            u.set(
                indicator,
                "y",
                u.plus(
                    Number(
                        (u.number(u.get(this, "_height")?)) - (u.number(u.get(this, "margin")?)),
                    ),
                    u.get(this, "_scrollYPadding")?,
                ),
            )?;
            u.set(indicator, "width", u.get(this, "availableWidth")?)?;
        }
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn create_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let bar = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollBar")?,
        );
        if u.truth(bar) {
            u.send(
                u.get(this, "_scrollBar")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "COMPLETE")?,
                    u.get(this, "onSBarDragEnd")?,
                ],
            )?;
            u.send(
                u.get(this, "_scrollBar")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "SELECT")?,
                    u.get(this, "onSBarDragStart")?,
                ],
            )?;
            u.send(
                u.get(bar, "track")?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "handleTrackPress")?,
                ],
            )?;
            if u.truth(u.get(bar, "upArrow")?) {
                u.send(
                    u.get(bar, "upArrow")?,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "handleTrackPress")?,
                    ],
                )?;
            }
            if u.truth(u.get(bar, "downArrow")?) {
                u.send(
                    u.get(bar, "downArrow")?,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "handleTrackPress")?,
                    ],
                )?;
            }
        }
        u.base_send(
            this,
            "scaleform.clik.controls.TileList",
            "createScrollBar",
            &[],
        )?;
        if u.truth(bar) {
            u.send(
                u.get(this, "_scrollBar")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "COMPLETE")?,
                    u.get(this, "onSBarDragEnd")?,
                ],
            )?;
            u.send(
                u.get(this, "_scrollBar")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "SELECT")?,
                    u.get(this, "onSBarDragStart")?,
                ],
            )?;
            u.send(
                u.get(bar, "track")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "handleTrackPress")?,
                ],
            )?;
            if u.truth(u.get(bar, "upArrow")?) {
                u.send(
                    u.get(bar, "upArrow")?,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "handleTrackPress")?,
                    ],
                )?;
            }
            if u.truth(u.get(bar, "downArrow")?) {
                u.send(
                    u.get(bar, "downArrow")?,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "handleTrackPress")?,
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn calculate_renderer_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer: Value;
        let measure_row = Flag(u.truth({
            let test = u.builtin(Builtin::IsNan, &[u.get(this, "_rowHeight")?])?;
            if !u.truth(test) {
                test
            } else {
                u.builtin(Builtin::IsNan, &[u.get(this, "_autoRowHeight")?])?
            }
        }));
        let measure_column = Flag(u.truth({
            let test = u.builtin(Builtin::IsNan, &[u.get(this, "_columnWidth")?])?;
            if !u.truth(test) {
                test
            } else {
                u.builtin(Builtin::IsNan, &[u.get(this, "_autoColumnWidth")?])?
            }
        }));
        if (u.truth(measure_row)) || (u.truth(measure_column)) {
            renderer = u.send(this, "createRenderer", &[Number(0.0)])?;
            if u.truth(measure_row) {
                u.set(this, "_autoRowHeight", u.get(renderer, "height")?)?;
            }
            if u.truth(measure_column) {
                u.set(this, "_autoColumnWidth", u.get(renderer, "width")?)?;
            }
            u.send(this, "cleanUpRenderer", &[renderer])?;
        }
        if u.compare(
            u.send(
                u.class("Math")?,
                "floor",
                &[Number(
                    (u.number(u.get(this, "availableHeight")?))
                        / (u.number(u.get(this, "rowHeight")?)),
                )],
            )?,
            u.send(
                u.class("Math")?,
                "ceil",
                &[Number(
                    (u.number(u.get(this, "availableHeight")?))
                        / (u.number(u.get(this, "rowHeight")?)),
                )],
            )?,
            Comparison::Less,
        ) {
            u.set(this, "extraRow", Number(1.0))?;
        } else {
            u.set(this, "extraRow", Number(0.0))?;
        }
        u.set(
            this,
            "_totalRows",
            u.plus(
                if u.equals(u.get(this, "_direction")?, u.text("vertical")) {
                    Number(1.0)
                } else {
                    Number(0.0)
                },
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.get(this, "availableHeight")?))
                            / (u.number(u.get(this, "rowHeight")?)),
                    )],
                )?,
            ),
        )?;
        u.set(
            this,
            "_totalColumns",
            Number(f64::from(
                (u.int(u.plus(
                    if u.equals(u.get(this, "_direction")?, u.text("vertical")) {
                        Number(0.0)
                    } else {
                        Number(1.0)
                    },
                    Number(
                        (u.number(u.get(this, "availableWidth")?))
                            / (u.number(u.get(this, "columnWidth")?)),
                    ),
                )))
                .wrapping_shr(0_i32 as u32),
            )),
        )?;
        u.set(
            this,
            "_totalRenderers",
            Number(
                (u.number(u.get(this, "_totalRows")?)) * (u.number(u.get(this, "_totalColumns")?)),
            ),
        )?;
        u.set(
            this,
            "_toMove",
            if u.equals(u.get(this, "_direction")?, u.text("vertical")) {
                u.get(this, "_totalColumns")?
            } else {
                u.get(this, "_totalRows")?
            },
        )?;
        Ok(Number(f64::from(
            u.int(u.get(this, "_totalRenderers")?) as u32
        )))
    }

    fn go_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let drag_delta: Value;
        let step: Value;
        let snapped: Value;
        let max_scroll: Value;
        if u.equals(u.get(this, "_direction")?, u.text("vertical")) {
            if u.equals(u.get(this, "_dragY")?, u.get(this, "mouseY")?) {
                return Ok(Undefined);
            }
            step = Number(f64::from(u.int(Number(
                (u.number(u.get(this, "_rowHeight")?)) / (u.number(u.get(this, "_pow")?)),
            ))));
            snapped = Number(f64::from(u.int(Number(
                (f64::from(u.int(Number(
                    ((u.number(u.get(this, "mouseY")?)) * (u.number(u.get(this, "scaleY")?)))
                        / (u.number(step)),
                )))) * (u.number(step)),
            ))));
            drag_delta = Number(f64::from(u.int(Number(
                (f64::from(u.int(Number(
                    ((u.number(u.get(this, "_dragY")?)) - (u.number(snapped))) / (u.number(step)),
                )))) * (u.number(step)),
            ))));
            if u.equals(drag_delta, Number(0.0)) {
                return Ok(Undefined);
            }
            u.set(this, "_dragY", snapped)?;
        } else {
            if u.equals(u.get(this, "_dragX")?, u.get(this, "mouseX")?) {
                return Ok(Undefined);
            }
            step = Number(f64::from(u.int(Number(
                (u.number(u.get(this, "_columnWidth")?)) / (u.number(u.get(this, "_pow")?)),
            ))));
            snapped = Number(f64::from(u.int(Number(
                (f64::from(u.int(Number(
                    ((u.number(u.get(this, "mouseX")?)) * (u.number(u.get(this, "scaleX")?)))
                        / (u.number(step)),
                )))) * (u.number(step)),
            ))));
            drag_delta = Number(f64::from(u.int(Number(
                (f64::from(u.int(Number(
                    ((u.number(u.get(this, "_dragX")?)) - (u.number(snapped))) / (u.number(step)),
                )))) * (u.number(step)),
            ))));
            if u.equals(drag_delta, Number(0.0)) {
                return Ok(Undefined);
            }
            u.set(this, "_dragX", snapped)?;
        }
        if u.truth(u.get(this, "_scrollBar")?) {
            {
                let target_obj = u.get(this, "_scrollBar")?;
                u.set(
                    target_obj,
                    "position",
                    u.plus(
                        u.get(target_obj, "position")?,
                        Number((u.number(drag_delta)) / (u.number(step))),
                    ),
                )?
            };
        } else {
            max_scroll = Number(
                (u.number(u.get(this, "_pow")?))
                    * (u.number(u.send(
                        u.class("Math")?,
                        "ceil",
                        &[u.plus(
                            Number(1.0),
                            Number(
                                ((u.number(u.path(this, &["_dataProvider", "length"])?))
                                    - ((u.number(u.get(this, "_totalRows")?))
                                        * (u.number(u.get(this, "_totalColumns")?))))
                                    / (u.number(
                                        if u.equals(
                                            u.get(this, "_direction")?,
                                            u.text("horizontal"),
                                        ) {
                                            u.get(this, "_totalRows")?
                                        } else {
                                            u.get(this, "_totalColumns")?
                                        },
                                    )),
                            ),
                        )],
                    )?)),
            );
            if u.compare(
                u.add(&[
                    Number(
                        (u.number(u.get(this, "_scrollPosition")?))
                            * (u.number(u.get(this, "_pow")?)),
                    ),
                    u.get(this, "_delta")?,
                    Number((u.number(drag_delta)) / (u.number(step))),
                ]),
                max_scroll,
                Comparison::Greater,
            ) {
                u.set(
                    this,
                    "scrollPosition",
                    u.send(u.class("Math")?, "max", &[max_scroll, Number(0.0)])?,
                )?;
            } else if u.compare(
                u.add(&[
                    Number(
                        (u.number(u.get(this, "_scrollPosition")?))
                            * (u.number(u.get(this, "_pow")?)),
                    ),
                    u.get(this, "_delta")?,
                    Number((u.number(drag_delta)) / (u.number(step))),
                ]),
                Number(0.0),
                Comparison::Less,
            ) {
                u.set(this, "scrollPosition", Number(0.0))?;
            } else {
                u.set(
                    this,
                    "scrollPosition",
                    u.add(&[
                        Number(
                            (u.number(u.get(this, "_scrollPosition")?))
                                * (u.number(u.get(this, "_pow")?)),
                        ),
                        u.get(this, "_delta")?,
                        Number((u.number(drag_delta)) / (u.number(step))),
                    ]),
                )?;
            }
        }
        Ok(Undefined)
    }

    fn st_drag(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        _ = Number(f64::from(u.int(Number(
            (u.number(u.get(this, "_rowHeight")?)) / (u.number(u.get(this, "_pow")?)),
        ))));
        u.set(
            this,
            "_dragX",
            Number((u.number(u.get(this, "mouseX")?)) * (u.number(u.get(this, "scaleX")?))),
        )?;
        u.set(
            this,
            "_dragY",
            Number((u.number(u.get(this, "mouseY")?)) * (u.number(u.get(this, "scaleY")?))),
        )?;
        if u.equals(
            u.get(event, "type")?,
            u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
        ) {
            if u.truth(u.get(this, "stage")?) {
                u.send(
                    u.get(this, "stage")?,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                        u.get(this, "stDrag")?,
                    ],
                )?;
            }
            u.set(this, "_inDrag", Flag(true))?;
            if u.truth(u.get(this, "_tween")?) {
                u.send(u.get(this, "_tween")?, "reset", &[])?;
                u.set(u.get(this, "_tween")?, "paused", Flag(true))?;
                u.set(this, "_scrollTween", Flag(false))?;
            }
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                    u.get(this, "goDrag")?,
                ],
            )?;
        } else if !u.equals(u.get(this, "_inDrag")?, Flag(false)) {
            u.set(this, "_inDrag", Flag(false))?;
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                    u.get(this, "goDrag")?,
                ],
            )?;
            if u.truth(u.get(this, "stage")?) {
                u.send(
                    u.get(this, "stage")?,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                        u.get(this, "stDrag")?,
                    ],
                )?;
            }
            u.send(this, "onSBarDragEnd", &[])?;
        }
        Ok(Undefined)
    }

    fn handle_track_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.compare(
            u.path(
                u.cast(
                    u.get(this, "_scrollBar")?,
                    u.class("scaleform.clik.controls.ScrollBar")?,
                ),
                &["thumb", "y"],
            )?,
            u.get(
                u.cast(
                    u.get(this, "_scrollBar")?,
                    u.class("scaleform.clik.controls.ScrollBar")?,
                ),
                "mouseY",
            )?,
            Comparison::Greater,
        ) {
            u.send(this, "scrollList", &[Number(1.0)])?;
        } else {
            u.send(this, "scrollList", &[Number(-1.0)])?;
        }
        u.send(event, "stopImmediatePropagation", &[])?;
        Ok(Undefined)
    }

    fn on_s_bar_drag_start(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_tween")?) {
            u.send(u.get(this, "_tween")?, "reset", &[])?;
            u.set(u.get(this, "_tween")?, "paused", Flag(true))?;
            u.set(this, "_scrollTween", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn on_s_bar_drag_end(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_scrollBar")?) {
            u.set(
                this,
                "_scrollTarget",
                Number(
                    (u.number(u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            (u.number(u.path(this, &["_scrollBar", "position"])?))
                                / (u.number(u.get(this, "_pow")?)),
                        )],
                    )?)) * (u.number(u.get(this, "_pow")?)),
                ),
            )?;
        } else {
            u.set(
                this,
                "_scrollTarget",
                Number(
                    (u.number(u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            (u.number(u.get(this, "pos")?)) / (u.number(u.get(this, "_pow")?)),
                        )],
                    )?)) * (u.number(u.get(this, "_pow")?)),
                ),
            )?;
        }
        u.send(this, "scrollList", &[Number(0.0)])?;
        Ok(Undefined)
    }

    fn end_tween(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_scrollTween", Flag(false))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_pow", Number(20.0))?;
        u.set(this, "_softScroll", Flag(true))?;
        u.set(this, "_dragX", Number(0.0))?;
        u.set(this, "_dragY", Number(0.0))?;
        u.set(this, "_mask", u.construct(u.class("Sprite")?, &[])?)?;
        u.base_init(this, "scaleform.clik.controls.TileList", &[])?;
        Ok(Undefined)
    }
}

pub mod tip_renderer {
    use super::*;
    pub const TIP_RENDERER: Panel = Panel {
        name: "scaleform.clik.controls.TipRenderer",
        base: "MovieClip",
        interfaces: &["scaleform.clik.interfaces.ITipRenderer"],
        shared: &[],
        instance: &[
            Field("_data", Kind::Reference),
            Read("data", get_data),
            Write("data", set_data),
            Method("invalidateData", invalidate_data),
        ],
        start: None,
        create: None,
    };

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_data")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_data", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn invalidate_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }
}

pub mod tool_tip {
    use super::*;
    pub const TOOL_TIP: Panel = Panel {
        name: "scaleform.clik.controls.ToolTip",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["scaleform.clik.interfaces.IToolTip"],
        shared: &[
            Field("tipContainer", Kind::Reference),
            Field("_tip_interval", Kind::Reference),
            Field("_lastTarget", Kind::Reference),
            Write("delay", set_delay),
            Read("delay", get_delay),
        ],
        instance: &[
            Field("tipEnabled", Kind::Boolean),
            Field("_tip_content", Kind::Reference),
            Field("_tip_contentName", Kind::String),
            Field("_data", Kind::Reference),
            Field("_tooltipRenderer", Kind::Reference),
            Field("_tooltipRendererName", Kind::String),
            Field("_tipRenderer", Kind::Reference),
            Field("isOver", Kind::Boolean),
            Read("tooltipRendererName", get_tooltip_renderer_name),
            Write("tooltipRendererName", set_tooltip_renderer_name),
            Write("tipData", set_tip_data),
            Read("tipData", get_tip_data),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("showTip", show_tip),
            Method("handleMouseMoveOverTip", handle_mouse_move_over_tip),
            Method("handleMouseMoveOutTip", handle_mouse_move_out_tip),
            Method("handleMouseMoveTip", handle_mouse_move_tip),
            Method("handleDeleted", handle_deleted),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_delay(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(u.get(this, "_tip_interval")?, "delay", value)?;
        Ok(Undefined)
    }

    fn get_delay(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_tip_interval", "delay"])?),
        )))
    }

    fn get_tooltip_renderer_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_tooltipRendererName")?, Kind::String))
    }

    fn set_tooltip_renderer_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let mut class_ref = Null;
        if ((u.truth(u.get(this, "_inspector")?)) && (u.equals(value, u.text(""))))
            || (u.equals(value, u.text("")))
        {
            return Ok(Undefined);
        }
        match (|| -> Reply<Option<Value>> {
            class_ref = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        if !class_ref.missing() {
            u.set(this, "_tooltipRenderer", class_ref)?;
        }
        Ok(Undefined)
    }

    fn set_tip_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_data")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_data", value)?;
        Ok(Undefined)
    }

    fn get_tip_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                u.get(this, "handleMouseMoveOverTip")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "handleMouseMoveOutTip")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "handleDeleted")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?)
            && u.truth(u.get(this, "_tooltipRenderer")?)
        {
            if u.get(this, "_data")?.missing() {
                u.send(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                    "reset",
                    &[],
                )?;
            }
            if (u.truth(u.get(this, "_tipRenderer")?)) && (u.truth(u.get(this, "_data")?)) {
                u.set(u.get(this, "_tipRenderer")?, "data", u.get(this, "_data")?)?;
            }
        }
        Ok(Undefined)
    }

    fn show_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "tipEnabled")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_tooltipRenderer")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_tooltipRenderer")?) {
            u.set(
                this,
                "_tipRenderer",
                u.construct(u.get(this, "_tooltipRenderer")?, &[])?,
            )?;
        }
        if !(u.truth(u.get(this, "_tipRenderer")?)) {
            return Ok(Undefined);
        }
        if (!(u.truth(u.get(this, "_data")?)))
            || (u.truth(u.send(
                u.class("scaleform.clik.managers.DragManager")?,
                "inDrag",
                &[],
            )?))
        {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
            return Ok(Undefined);
        }
        u.send(
            u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
            "reset",
            &[],
        )?;
        if !(u.truth(u.get(this, "_tip_content")?)) {
            if u.truth(u.get(this, "_data")?) {
                u.set(u.get(this, "_tipRenderer")?, "data", u.get(this, "_data")?)?;
            }
            u.set(
                this,
                "_tip_content",
                u.cast(u.get(this, "_tipRenderer")?, u.class("Sprite")?),
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
                "addChild",
                &[u.get(this, "_tip_content")?],
            )?;
            u.set(u.get(this, "_tip_content")?, "mouseEnabled", Flag(false))?;
            u.set(u.get(this, "_tip_content")?, "mouseChildren", Flag(false))?;
        } else {
            u.set(
                this,
                "_tip_content",
                u.cast(u.get(this, "_tipRenderer")?, u.class("Sprite")?),
            )?;
            u.set(u.get(this, "_tipRenderer")?, "data", u.get(this, "_data")?)?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
                "addChild",
                &[u.get(this, "_tip_content")?],
            )?;
            u.set(u.get(this, "_tip_content")?, "mouseEnabled", Flag(false))?;
            u.set(u.get(this, "_tip_content")?, "mouseChildren", Flag(false))?;
        }
        u.set(
            u.get(this, "_tip_content")?,
            "x",
            u.plus(u.path(this, &["stage", "mouseX"])?, Number(20.0)),
        )?;
        u.set(
            u.get(this, "_tip_content")?,
            "y",
            u.plus(u.path(this, &["stage", "mouseY"])?, Number(20.0)),
        )?;
        if u.compare(
            u.path(this, &["_tip_content", "y"])?,
            Number(0.0),
            Comparison::Less,
        ) {
            u.set(u.get(this, "_tip_content")?, "y", Number(4.0))?;
        }
        if u.compare(
            u.path(this, &["_tip_content", "x"])?,
            Number(0.0),
            Comparison::Less,
        ) {
            u.set(u.get(this, "_tip_content")?, "x", Number(4.0))?;
        }
        if u.compare(
            u.path(this, &["_tip_content", "y"])?,
            Number(0.0),
            Comparison::Less,
        ) {
            u.set(u.get(this, "_tip_content")?, "y", Number(4.0))?;
        }
        if u.compare(
            u.plus(
                u.path(this, &["_tip_content", "x"])?,
                u.path(this, &["_tip_content", "width"])?,
            ),
            u.path(this, &["stage", "stageWidth"])?,
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_tip_content")?,
                "x",
                u.plus(
                    Number(
                        (u.number(u.path(this, &["stage", "mouseX"])?))
                            - (u.number(u.path(this, &["_tip_content", "width"])?)),
                    ),
                    Number(4.0),
                ),
            )?;
        }
        if u.compare(
            u.plus(
                u.path(this, &["_tip_content", "y"])?,
                u.path(this, &["_tip_content", "height"])?,
            ),
            u.path(this, &["stage", "stageHeight"])?,
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_tip_content")?,
                "y",
                Number(
                    ((u.number(u.path(this, &["stage", "mouseY"])?))
                        - (u.number(u.path(this, &["_tip_content", "height"])?)))
                        - (4.0),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_move_over_tip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !(u.truth(u.get(this, "_tooltipRenderer")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.send(
            u.class("scaleform.clik.managers.DragManager")?,
            "inDrag",
            &[],
        )?)) {
            if (u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_lastTarget")?))
                && (!u.equals(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "_lastTarget")?,
                    this,
                ))
            {
                u.send(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "_lastTarget")?,
                    "handleDeleted",
                    &[Null],
                )?;
            }
            if (u.truth(u.get(this, "_tip_content")?))
                && (u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?))
                && u.truth(u.send(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
                    "contains",
                    &[u.get(this, "_tip_content")?],
                )?)
            {
                u.send(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
                    "removeChild",
                    &[u.get(this, "_tip_content")?],
                )?;
            }
            u.set(
                u.class("scaleform.clik.controls.ToolTip")?,
                "_lastTarget",
                this,
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "start",
                &[],
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "addEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "showTip")?,
                ],
            )?;
            u.send(event, "stopPropagation", &[])?;
        }
        u.set(this, "isOver", Flag(true))?;
        Ok(Undefined)
    }

    fn handle_mouse_move_out_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_tooltipRenderer")?)) {
            return Ok(Undefined);
        }
        u.set(this, "isOver", Flag(false))?;
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
        }
        if u.truth(u.get(this, "_tip_content")?)
            && (u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?))
            && (u.truth(u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?))
        {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
                "removeChild",
                &[u.get(this, "_tip_content")?],
            )?;
        }
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "showTip")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_move_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "isOver")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_tipRenderer")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "start",
                &[],
            )?;
        }
        if u.truth(u.get(this, "_tip_content")?)
            && u.truth(u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?)
        {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
                "removeChild",
                &[u.get(this, "_tip_content")?],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_deleted(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((u.truth(u.get(this, "_tip_content")?))
            && (u.truth(u.path(this, &["_tip_content", "parent"])?)))
            && (u.truth(u.send(
                u.path(this, &["_tip_content", "parent"])?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?))
        {
            u.send(
                u.path(this, &["_tip_content", "parent"])?,
                "removeChild",
                &[u.get(this, "_tip_content")?],
            )?;
        }
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "showTip")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_tip_interval",
            u.construct(u.class("Timer")?, &[Number(300.0)])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "tipEnabled", Flag(true))?;
        u.set(this, "_tip_contentName", u.text("name"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(
            u.class("scaleform.clik.controls.ToolTip")?,
            "delay",
            Number(300.0),
        )?;
        Ok(Undefined)
    }
}
