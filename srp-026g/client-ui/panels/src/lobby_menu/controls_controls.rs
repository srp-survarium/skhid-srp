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
            u.cast(u.get(event, "currentTarget")?, u.class("IEventDispatcher")?),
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

pub mod dropdown_menu {
    use super::*;
    pub const DROPDOWN_MENU: Panel = Panel {
        name: "scaleform.clik.controls.DropdownMenu",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("dropdown", Kind::Reference),
            Field("itemRenderer", Kind::Reference),
            Field("scrollBar", Kind::Reference),
            Field("menuWrapping", Kind::String),
            Field("menuDirection", Kind::String),
            Field("menuWidth", Kind::Number),
            Field("menuMargin", Kind::Number),
            Field("menuRowCount", Kind::Number),
            Field("menuRowsFixed", Kind::Boolean),
            Field("menuPadding", Kind::Reference),
            Field("menuOffset", Kind::Reference),
            Field("thumbOffsetTop", Kind::Number),
            Field("thumbOffsetBottom", Kind::Number),
            Field("_selectedIndex", Kind::Int),
            Field("_dataProvider", Kind::Reference),
            Field("_labelField", Kind::String),
            Field("_labelFunction", Kind::Reference),
            Field("_popup", Kind::Reference),
            Field("_dropdownRef", Kind::Reference),
            Method("initialize", initialize),
            Read("autoRepeat", get_auto_repeat),
            Write("autoRepeat", set_auto_repeat),
            Read("data", get_data),
            Write("data", set_data),
            Read("label", get_label),
            Write("label", set_label),
            Read("selected", get_selected),
            Write("selected", set_selected),
            Read("toggle", get_toggle),
            Write("toggle", set_toggle),
            Write("inspectableMenuPadding", set_inspectable_menu_padding),
            Write("inspectableMenuOffset", set_inspectable_menu_offset),
            Write("inspectableThumbOffset", set_inspectable_thumb_offset),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("selectedIndex", get_selected_index),
            Write("selectedIndex", set_selected_index),
            Read("dataProvider", get_data_provider),
            Write("dataProvider", set_data_provider),
            Read("labelField", get_label_field),
            Write("labelField", set_label_field),
            Read("labelFunction", get_label_function),
            Write("labelFunction", set_label_function),
            Method("itemToLabel", item_to_label),
            Method("open", open),
            Method("close", close),
            Method("invalidateSelectedIndex", invalidate_selected_index),
            Method("handleInput", handle_input),
            Method("toString", to_string),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("handleClick", handle_click),
            Method("handleDataChange", handle_data_change),
            Method("populateText", populate_text),
            Method("updateLabel", update_label),
            Method("showDropdown", show_dropdown),
            Method("hideDropdown", hide_dropdown),
            Method("handleMenuItemClick", handle_menu_item_click),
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
        u.set(
            this,
            "menuOffset",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[Number(0.0), Number(0.0), Number(0.0), Number(0.0)],
            )?,
        )?;
        u.set(
            this,
            "menuPadding",
            u.construct(
                u.class("scaleform.clik.utils.Padding")?,
                &[Number(0.0), Number(0.0), Number(0.0), Number(0.0)],
            )?,
        )?;
        u.base_send(this, "scaleform.clik.controls.Button", "initialize", &[])?;
        Ok(Undefined)
    }

    fn get_auto_repeat(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn set_auto_repeat(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Null)
    }

    fn set_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_label(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.text(""))
    }

    fn set_label(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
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

    fn get_toggle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.controls.Button",
            "toggle",
        )?)))
    }

    fn set_toggle(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.Button", "toggle", value)?;
        Ok(Undefined)
    }

    fn set_inspectable_menu_padding(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(u.get(this, "componentInspectorSetting")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "menuPadding",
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

    fn set_inspectable_menu_offset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(u.get(this, "componentInspectorSetting")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "menuOffset",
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

    fn set_inspectable_thumb_offset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(u.get(this, "componentInspectorSetting")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "thumbOffsetTop",
            Number(u.number(u.get(value, "top")?)),
        )?;
        u.set(
            this,
            "thumbOffsetBottom",
            Number(u.number(u.get(value, "bottom")?)),
        )?;
        Ok(Undefined)
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.Button", "focusable", value)?;
        Ok(Undefined)
    }

    fn get_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_selectedIndex")?))))
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        let list: Value;
        let scroll_offset: Value;
        if u.equals(u.get(this, "_selectedIndex")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_selectedIndex", value)?;
        u.send(this, "invalidateSelectedIndex", &[])?;
        if !u.get(this, "_dropdownRef")?.missing() {
            list = u.cast(
                u.get(this, "_dropdownRef")?,
                u.class("scaleform.clik.controls.CoreList")?,
            );
            scroll_offset = Number(f64::from(u.int(
                if u.is(list, u.class("scaleform.clik.controls.ScrollingList")?) {
                    u.get(
                        u.cast(list, u.class("scaleform.clik.controls.ScrollingList")?),
                        "scrollPosition",
                    )?
                } else {
                    Number(0.0)
                },
            ) as u32));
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
                        u.send(
                            list,
                            "getRendererAt",
                            &[u.get(this, "_selectedIndex")?, scroll_offset],
                        )?,
                        u.at(
                            u.get(this, "_dataProvider")?,
                            u.get(this, "_selectedIndex")?,
                        )?,
                    ],
                )?],
            )?;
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
        let item_count = Number(f64::from(
            u.int(u.path(this, &["_dataProvider", "length"])?),
        ));
        if ((!(u.truth(u.get(this, "menuRowsFixed")?)))
            && (u.compare(item_count, Number(0.0), Comparison::Greater)))
            && (u.compare(item_count, u.get(this, "menuRowCount")?, Comparison::Less))
        {
            u.set(this, "menuRowCount", item_count)?;
        }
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

    fn item_to_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if item.missing() {
            return Ok(u.text(""));
        }
        if !u.get(this, "_labelFunction")?.missing() {
            return Ok(u.coerce(u.send(this, "_labelFunction", &[item])?, Kind::String));
        }
        if u.is(item, u.class("String")?) {
            return Ok(u.coerce(u.send(item, "toString", &[])?, Kind::String));
        }
        if (!u.get(this, "_labelField")?.missing())
            && (!u.at(item, u.get(this, "_labelField")?)?.missing())
        {
            return Ok(u.coerce(u.at(item, u.get(this, "_labelField")?)?, Kind::String));
        }
        Ok(u.coerce(u.send(item, "toString", &[])?, Kind::String))
    }

    fn open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "selected", Flag(true))?;
        u.send(this, "showDropdown", &[])?;
        if u.truth(u.get(this, "_dropdownRef")?) {
            u.send(
                u.class("survarium.controls.Transient")?,
                "open",
                &[u.get(this, "_dropdownRef")?, this, u.get(this, "close")?],
            )?;
        }
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let list = u.cast(u.get(this, "_dropdownRef")?, u.class("DisplayObject")?);
        u.set(this, "selected", Flag(false))?;
        u.send(this, "hideDropdown", &[])?;
        if u.truth(list) {
            u.send(u.class("survarium.controls.Transient")?, "closed", &[list])?;
        }
        Ok(Undefined)
    }

    fn invalidate_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("selectedIndex")])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        if (!u.get(this, "_dropdownRef")?.missing()) && (u.truth(u.get(this, "selected")?)) {
            u.send(u.get(this, "_dropdownRef")?, "handleInput", &[event])?;
            if u.truth(u.get(event, "handled")?) {
                return Ok(Undefined);
            }
        }
        u.base_send(
            this,
            "scaleform.clik.controls.Button",
            "handleInput",
            &[event],
        )?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK DropdownMenu "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.send(this, "isInvalid", &[u.text("selectedIndex")])?))
            || (u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
        {
            u.send(
                u.get(this, "_dataProvider")?,
                "requestItemAt",
                &[u.get(this, "_selectedIndex")?, u.get(this, "populateText")?],
            )?;
            u.send(this, "invalidateData", &[])?;
        }
        u.base_send(this, "scaleform.clik.controls.Button", "draw", &[])?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "changeFocus", &[])?;
        if (u.truth(u.get(this, "_selected")?)) && (u.truth(u.get(this, "_dropdownRef")?)) {
            u.send(this, "close", &[])?;
        }
        Ok(Undefined)
    }

    fn handle_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_selected")?)) {
            u.send(this, "open", &[])?;
        } else {
            u.send(this, "close", &[])?;
        }
        u.base_send(this, "scaleform.clik.controls.Button", "handleClick", &[])?;
        Ok(Undefined)
    }

    fn handle_data_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn populate_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        u.send(this, "updateLabel", &[item])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn update_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        u.set(this, "_label", u.send(this, "itemToLabel", &[item])?)?;
        Ok(Undefined)
    }

    fn show_dropdown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut menu = Null;
        let class_ref: Value;
        if u.get(this, "dropdown")?.missing() {
            return Ok(Undefined);
        }
        if (u.is(u.get(this, "dropdown")?, u.class("String")?))
            && (!u.equals(u.get(this, "dropdown")?, u.text("")))
        {
            class_ref = u.cast(
                u.builtin(
                    Builtin::Definition,
                    &[u.send(u.get(this, "dropdown")?, "toString", &[])?],
                )?,
                u.class("Class")?,
            );
            if !class_ref.missing() {
                menu = u.cast(
                    u.construct(class_ref, &[])?,
                    u.class("scaleform.clik.controls.CoreList")?,
                );
            }
        }
        if u.truth(menu) {
            if (u.is(u.get(this, "itemRenderer")?, u.class("String")?))
                && (!u.equals(u.get(this, "itemRenderer")?, u.text("")))
            {
                u.set(
                    menu,
                    "itemRenderer",
                    u.cast(
                        u.builtin(
                            Builtin::Definition,
                            &[u.send(u.get(this, "itemRenderer")?, "toString", &[])?],
                        )?,
                        u.class("Class")?,
                    ),
                )?;
            } else if u.is(u.get(this, "itemRenderer")?, u.class("Class")?) {
                u.set(
                    menu,
                    "itemRenderer",
                    u.cast(u.get(this, "itemRenderer")?, u.class("Class")?),
                )?;
            }
            if (u.is(u.get(this, "scrollBar")?, u.class("String")?))
                && (!u.equals(u.get(this, "scrollBar")?, u.text("")))
            {
                u.set(
                    menu,
                    "scrollBar",
                    u.cast(
                        u.builtin(
                            Builtin::Definition,
                            &[u.send(u.get(this, "scrollBar")?, "toString", &[])?],
                        )?,
                        u.class("Class")?,
                    ),
                )?;
            } else if u.is(u.get(this, "scrollBar")?, u.class("Class")?) {
                u.set(
                    menu,
                    "scrollBar",
                    u.cast(u.get(this, "scrollBar")?, u.class("Class")?),
                )?;
            }
            u.set(menu, "selectedIndex", u.get(this, "_selectedIndex")?)?;
            u.set(
                menu,
                "width",
                if u.equals(u.get(this, "menuWidth")?, Number(-1.0)) {
                    u.add(&[
                        u.get(this, "width")?,
                        u.path(this, &["menuOffset", "left"])?,
                        u.path(this, &["menuOffset", "right"])?,
                    ])
                } else {
                    u.get(this, "menuWidth")?
                },
            )?;
            u.set(menu, "dataProvider", u.get(this, "_dataProvider")?)?;
            u.set(menu, "padding", u.get(this, "menuPadding")?)?;
            u.set(menu, "wrapping", u.get(this, "menuWrapping")?)?;
            u.set(menu, "margin", u.get(this, "menuMargin")?)?;
            u.set(
                menu,
                "thumbOffset",
                u.record(&[
                    ("top", u.get(this, "thumbOffsetTop")?),
                    ("bottom", u.get(this, "thumbOffsetBottom")?),
                ]),
            )?;
            u.set(menu, "focusTarget", this)?;
            u.set(
                menu,
                "rowCount",
                if u.compare(u.get(this, "menuRowCount")?, Number(1.0), Comparison::Less) {
                    Number(5.0)
                } else {
                    u.get(this, "menuRowCount")?
                },
            )?;
            u.set(menu, "labelField", u.get(this, "_labelField")?)?;
            u.set(menu, "labelFunction", u.get(this, "_labelFunction")?)?;
            u.send(
                menu,
                "addEventListener",
                &[
                    u.text("itemClick"),
                    u.get(this, "handleMenuItemClick")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.set(this, "_dropdownRef", menu)?;
            u.send(
                u.class("scaleform.clik.managers.PopUpManager")?,
                "show",
                &[
                    menu,
                    u.plus(u.get(this, "x")?, u.path(this, &["menuOffset", "left"])?),
                    if u.equals(u.get(this, "menuDirection")?, u.text("down")) {
                        u.add(&[
                            u.get(this, "y")?,
                            u.get(this, "height")?,
                            u.path(this, &["menuOffset", "top"])?,
                        ])
                    } else {
                        u.plus(
                            Number(
                                (u.number(u.get(this, "y")?))
                                    - (u.number(u.path(this, &["_dropdownRef", "height"])?)),
                            ),
                            u.path(this, &["menuOffset", "bottom"])?,
                        )
                    },
                    u.get(this, "parent")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn hide_dropdown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_dropdownRef")?) {
            u.send(
                u.path(this, &["_dropdownRef", "parent"])?,
                "removeChild",
                &[u.get(this, "_dropdownRef")?],
            )?;
            u.set(this, "_dropdownRef", Undefined)?;
        }
        Ok(Undefined)
    }

    fn handle_menu_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.set(this, "selectedIndex", u.get(event, "index")?)?;
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "dropdown", u.text("CLIKScrollingList"))?;
        u.set(this, "itemRenderer", u.text("CLIKListItemRenderer"))?;
        u.set(this, "menuWrapping", u.text("normal"))?;
        u.set(this, "menuDirection", u.text("down"))?;
        u.set(this, "menuWidth", Number(-1.0))?;
        u.set(this, "menuMargin", Number(1.0))?;
        u.set(this, "menuRowCount", Number(5.0))?;
        u.set(this, "menuRowsFixed", Flag(true))?;
        u.set(this, "_selectedIndex", Number(-1.0))?;
        u.set(this, "_labelField", u.text("label"))?;
        u.base_init(this, "scaleform.clik.controls.Button", &[])?;
        Ok(Undefined)
    }
}

pub mod scrolling_list_smooth {
    use super::*;
    pub const SCROLLING_LIST_SMOOTH: Panel = Panel {
        name: "scaleform.clik.controls.ScrollingListSmooth",
        base: "scaleform.clik.controls.ScrollingList",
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
            Field("_lastIdex", Kind::Boolean),
            Field("_draggable", Kind::Boolean),
            Field("_dragX", Kind::Number),
            Field("_dragY", Kind::Number),
            Field("_maskAutoResize", Kind::Boolean),
            Field("_rowScroll", Kind::Uint),
            Field("_mask", Kind::Reference),
            Write("rowScroll", set_row_scroll),
            Read("rowScroll", get_row_scroll),
            Write("maskAutoResize", set_mask_auto_resize),
            Read("maskAutoResize", get_mask_auto_resize),
            Read("scrollPosition", get_scroll_position),
            Write("scrollPosition", set_scroll_position),
            Read("draggable", get_draggable),
            Write("draggable", set_draggable),
            Read("scrollYPadding", get_scroll_y_padding),
            Write("scrollYPadding", set_scroll_y_padding),
            Read("pos", get_pos),
            Write("pos", set_pos),
            Method("playScrollTween", play_scroll_tween),
            Method("getScrollable", get_scrollable),
            Method("getRendererAt", get_renderer_at),
            Method("scrollToIndex", scroll_to_index),
            Method("draw", draw),
            Method("updateSelectedIndex", update_selected_index),
            Method("updateScrollBar", update_scroll_bar),
            Method("scrollList", scroll_list),
            Method("drawScrollBar", draw_scroll_bar),
            Method("createScrollBar", create_scroll_bar),
            Method("calculateRendererTotal", calculate_renderer_total),
            Method("refreshData", refresh_data),
            Method("populateData", populate_data),
            Method("getMexScrollPosition", get_mex_scroll_position),
            Method("updateRenderers", update_renderers),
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

    fn set_row_scroll(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_rowScroll", value)?;
        u.send(this, "updateRenderers", &[])?;
        Ok(Undefined)
    }

    fn get_row_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_rowScroll")?) as u32)))
    }

    fn set_mask_auto_resize(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_maskAutoResize", value)?;
        Ok(Undefined)
    }

    fn get_mask_auto_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_maskAutoResize")?)))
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
        let max_scroll = Number(u.number(u.send(this, "getMexScrollPosition", &[])?));
        if (u.equals(
            value,
            Number((u.number(max_scroll)) * (u.number(u.get(this, "_pow")?))),
        )) && (!u.equals(value, Number(0.0)))
        {
            u.set(this, "_delta", u.get(this, "_pow")?)?;
            u.set(this, "_lastIdex", Flag(true))?;
        } else {
            u.set(this, "_lastIdex", Flag(false))?;
        }
        let row_index = Number(f64::from(u.int(Number(f64::from(
            u.int(Number((u.number(value)) / (u.number(u.get(this, "_pow")?)))),
        )))));
        if (!u.equals(
            value,
            Number((u.number(max_scroll)) * (u.number(u.get(this, "_pow")?))),
        )) && (!u.equals(u.get(this, "_lastDelta")?, max_scroll))
        {
            if u.compare(
                Number((u.number(row_index)) - (u.number(u.get(this, "_lastDelta")?))),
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
                Number((u.number(row_index)) - (u.number(u.get(this, "_lastDelta")?))),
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
        u.set(this, "_lastDelta", row_index)?;
        u.send(this, "updateRenderers", &[])?;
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

    fn play_scroll_tween(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_rowScroll", u.get(this, "_rowHeight")?)?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[this, Number(0.2), u.record(&[("rowScroll", Number(0.0))])],
        )?;
        Ok(Undefined)
    }

    fn get_scrollable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.compare(
            Number(
                (u.number(u.path(this, &["_dataProvider", "length"])?))
                    - (u.number(u.get(this, "_totalRenderers")?)),
            ),
            Number(-1.0),
            Comparison::Greater,
        )))
    }

    fn get_renderer_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let offset = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))),
        ));

        if u.get(this, "_renderers")?.missing() {
            return Ok(Null);
        }
        let max_scroll = Number(u.number(u.plus(
            u.send(
                u.class("Math")?,
                "ceil",
                &[Number(
                    (u.number(u.path(this, &["_dataProvider", "length"])?))
                        - (u.number(u.get(this, "_rowCount")?)),
                )],
            )?,
            Number(1.0),
        )));
        let start_index = Number(u.number(
            if (u.equals(offset, max_scroll)) && (u.truth(max_scroll)) {
                Number((u.number(offset)) - (1.0))
            } else {
                offset
            },
        ));
        let renderer_index = Number(f64::from(
            u.int(Number((u.number(item_index)) - (u.number(start_index)))) as u32,
        ));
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
        let item_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if u.equals(u.get(this, "_totalRenderers")?, Number(0.0)) {
            return Ok(Undefined);
        }
        let per_row = Number(1.0);
        let first_visible =
            Number((u.number(u.get(this, "_scrollPosition")?)) * (u.number(per_row)));
        if (u.compare(item_index, first_visible, Comparison::GreaterEqual))
            && (u.compare(
                item_index,
                u.plus(first_visible, u.get(this, "_rowCount")?),
                Comparison::Less,
            ))
        {
            if u.truth(u.get(this, "_softScroll")?) {
                u.set(
                    this,
                    "_scrollTarget",
                    Number(
                        (f64::from(
                            (u.int(Number((u.number(item_index)) / (u.number(per_row)))))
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
                            (u.int(Number((u.number(item_index)) / (u.number(per_row)))))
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
                            (u.int(Number((u.number(item_index)) / (u.number(per_row)))))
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
                            (u.int(Number((u.number(item_index)) / (u.number(per_row)))))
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
                            (u.int(Number((u.number(item_index)) / (u.number(per_row)))))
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
                            (u.int(Number((u.number(item_index)) / (u.number(per_row)))))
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
                                    &[Number((u.number(item_index)) / (u.number(per_row)))],
                                )?)) - (u.number(u.get(this, "_rowCount")?)),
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
                                    &[Number((u.number(item_index)) / (u.number(per_row)))],
                                )?)) - (u.number(u.get(this, "_rowCount")?)),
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
                                    &[Number((u.number(item_index)) / (u.number(per_row)))],
                                )?)) - (u.number(u.get(this, "_rowCount")?)),
                            ),
                            Number(1.0),
                        ))),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let max_scroll: Value;
        let mask_height: Value;
        let sb_display: Value;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            max_scroll = Number(u.number(u.plus(
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.path(this, &["_dataProvider", "length"])?))
                            - (u.number(u.get(this, "_rowCount")?)),
                    )],
                )?,
                Number(1.0),
            )));
            if (!u.equals(u.get(this, "_scrollPosition")?, max_scroll))
                && (u.equals(u.get(this, "_delta")?, u.get(this, "_pow")?))
            {
                u.set(this, "_delta", Number(0.0))?;
            }
        }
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
        u.base_send(this, "scaleform.clik.controls.ScrollingList", "draw", &[])?;
        if (u.truth(u.send(this, "isInvalid", &[u.text("scrollBar")])?))
            || (u.truth(u.send(this, "isInvalid", &[u.text("size")])?))
        {
            sb_display = u.cast(u.get(this, "_scrollBar")?, u.class("DisplayObject")?);
            if (u.truth(sb_display))
                && (u.truth(u.send(u.get(this, "container")?, "contains", &[sb_display])?))
            {
                u.send(u.get(this, "container")?, "addChild", &[sb_display])?;
            }
        }
        if u.truth(u.get(this, "_maskAutoResize")?) {
            u.set(
                u.get(this, "_mask")?,
                "width",
                u.path(this, &["container", "width"])?,
            )?;
        }
        Ok(Undefined)
    }

    fn update_selected_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let past_bottom: Value;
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
        let mut renderer = u.send(
            this,
            "getRendererAt",
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "_scrollPosition")?,
            ],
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
            &[
                u.get(this, "_selectedIndex")?,
                u.get(this, "_scrollPosition")?,
            ],
        )?;
        if !renderer.missing() {
            past_bottom = Flag(u.compare(
                u.plus(u.get(renderer, "y")?, u.get(this, "rowHeight")?),
                Number(
                    ((u.number(u.get(this, "_rowCount")?)) - (1.0))
                        * (u.number(u.get(this, "rowHeight")?)),
                ),
                Comparison::Greater,
            ));
            if u.truth(past_bottom) {
                if u.truth(u.get(this, "_tween")?) {
                    u.set(u.get(this, "_tween")?, "paused", Flag(true))?;
                }
                u.set(
                    this,
                    "_scrollTarget",
                    Number(
                        (u.number(u.get(this, "_selectedIndex")?))
                            - (((u.number(u.path(this, &["_renderers", "length"])?))
                                - ((u.number(u.get(this, "_toMove")?)) * (2.0)))
                                * (u.number(u.get(this, "_pow")?))),
                    ),
                )?;
                u.send(
                    this,
                    "scrollToIndex",
                    &[Number(
                        (u.number(u.get(this, "_selectedIndex")?))
                            - ((u.number(u.path(this, &["_renderers", "length"])?))
                                - ((u.number(u.get(this, "_toMove")?)) * (2.0))),
                    )],
                )?;
            } else if (u.compare(u.get(renderer, "y")?, Number(0.0), Comparison::Less))
                || (u.compare(u.get(renderer, "x")?, Number(0.0), Comparison::Less))
            {
                u.send(this, "scrollToIndex", &[u.get(this, "_selectedIndex")?])?;
            }
            u.set(renderer, "selected", Flag(true))?;
            u.send(renderer, "validateNow", &[])?;
        } else {
            if u.compare(old_index, u.get(this, "_selectedIndex")?, Comparison::Less) {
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
                    &[
                        u.get(this, "_selectedIndex")?,
                        u.get(this, "_scrollPosition")?,
                    ],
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
        let max_scroll = Number(
            (u.number(u.send(
                u.class("Math")?,
                "ceil",
                &[u.path(this, &["_dataProvider", "length"])?],
            )?)) - (u.number(u.get(this, "_rowCount")?)),
        );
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
                    Number(
                        (u.number(u.get(this, "_rowCount")?)) * (u.number(u.get(this, "_pow")?)),
                    ),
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
        } else if u.truth(u.get(this, "_lastIdex")?) {
            u.set(
                this,
                "scrollPosition",
                u.path(this, &["_scrollBar", "position"])?,
            )?;
        }
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn scroll_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let delta = Number(f64::from(u.int(Value::arg(args, 0))));

        let max_target = Number(
            (u.number(u.get(this, "_pow")?))
                * (u.number(u.send(this, "getMexScrollPosition", &[])?)),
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
        if !(u.truth(u.get(this, "_autoScrollBar")?)) {
            return Ok(Undefined);
        }
        let indicator = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        );
        u.set(indicator, "rotation", Number(0.0))?;
        u.set(
            indicator,
            "x",
            u.plus(
                Number((u.number(u.get(this, "_width")?)) - (u.number(u.get(indicator, "width")?))),
                u.get(this, "margin")?,
            ),
        )?;
        u.set(indicator, "y", u.get(this, "margin")?)?;
        u.set(
            indicator,
            "height",
            Number(
                (f64::from(u.int(Number((u.number(u.get(this, "_rowCount")?)) - (1.0)))))
                    * (u.number(u.get(this, "rowHeight")?)),
            ),
        )?;
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn create_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut sb = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollBar")?,
        );
        if u.truth(u.get(this, "_scrollBar")?) {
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
            if u.truth(u.get(sb, "track")?) {
                u.send(
                    u.get(sb, "track")?,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "handleTrackPress")?,
                    ],
                )?;
            }
            if u.truth(u.get(sb, "upArrow")?) {
                u.send(
                    u.get(sb, "upArrow")?,
                    "removeEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "handleTrackPress")?,
                    ],
                )?;
            }
            if u.truth(u.get(sb, "downArrow")?) {
                u.send(
                    u.get(sb, "downArrow")?,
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
            "scaleform.clik.controls.ScrollingList",
            "createScrollBar",
            &[],
        )?;
        sb = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollBar")?,
        );
        if u.truth(u.get(this, "_scrollBar")?) {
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
            if u.truth(u.get(sb, "track")?) {
                u.send(
                    u.get(sb, "track")?,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "handleTrackPress")?,
                    ],
                )?;
            }
            if u.truth(u.get(sb, "upArrow")?) {
                u.send(
                    u.get(sb, "upArrow")?,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                        u.get(this, "handleTrackPress")?,
                    ],
                )?;
            }
            if u.truth(u.get(sb, "downArrow")?) {
                u.send(
                    u.get(sb, "downArrow")?,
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
        let needs_row_height = Flag(u.truth({
            let test = u.builtin(Builtin::IsNan, &[u.get(this, "_rowHeight")?])?;
            if !u.truth(test) {
                test
            } else {
                u.builtin(Builtin::IsNan, &[u.get(this, "_autoRowHeight")?])?
            }
        }));
        if u.truth(needs_row_height) {
            renderer = u.send(this, "createRenderer", &[Number(0.0)])?;
            if u.truth(needs_row_height) {
                u.set(this, "_autoRowHeight", u.get(renderer, "height")?)?;
            }
            u.send(this, "cleanUpRenderer", &[renderer])?;
        }
        u.set(
            this,
            "_rowCount",
            u.plus(
                Number(1.0),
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
        u.set(this, "_totalRenderers", u.get(this, "_rowCount")?)?;
        u.set(this, "_toMove", Number(1.0))?;
        Ok(Number(f64::from(
            u.int(u.get(this, "_totalRenderers")?) as u32
        )))
    }

    fn refresh_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let start_index = Number(f64::from(u.int(u.send(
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
        )?) as u32));
        u.set(this, "_scrollPosition", start_index)?;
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
                start_index,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                        Number(
                            (u.number(u.plus(start_index, u.get(this, "_totalRenderers")?)))
                                - (1.0),
                        ),
                    ],
                )?,
                u.get(this, "populateData")?,
            ],
        )?;
        u.send(this, "updateRenderers", &[])?;
        Ok(Undefined)
    }

    fn populate_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);

        let mut renderer: Value;
        let mut item_index: Value;
        let mut list_data: Value;
        let item_count = Number(f64::from(u.int(u.get(items, "length")?) as u32));
        let renderer_count = Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?) as u32
        ));
        let mut i = Number(0.0);

        while u.compare(i, renderer_count, Comparison::Less) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            item_index = Number(f64::from(
                u.int(u.plus(u.get(this, "_scrollPosition")?, i)) as u32
            ));
            list_data = u.construct(
                u.class("scaleform.clik.data.ListData")?,
                &[
                    item_index,
                    u.send(this, "itemToLabel", &[u.at(items, i)?])?,
                    Flag(u.equals(u.get(this, "_selectedIndex")?, item_index)),
                ],
            )?;
            u.set(
                renderer,
                "enabled",
                if u.compare(i, item_count, Comparison::GreaterEqual) {
                    Flag(false)
                } else {
                    Flag(true)
                },
            )?;
            u.send(renderer, "setListData", &[list_data])?;
            u.send(renderer, "setData", &[u.at(items, i)?])?;
            u.send(renderer, "validateNow", &[])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn get_mex_scroll_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.plus(
            u.send(
                u.class("Math")?,
                "ceil",
                &[Number(
                    (u.number(u.path(this, &["_dataProvider", "length"])?))
                        - (u.number(u.get(this, "_rowCount")?)),
                )],
            )?,
            Number(1.0),
        )))))
    }

    fn update_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let renderer_count = Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?) as u32
        ));
        let mut i = Number(0.0);

        while u.compare(i, renderer_count, Comparison::Less) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            u.set(
                renderer,
                "y",
                Number(
                    ((u.number(u.plus(
                        Number((u.number(i)) * (u.number(u.get(this, "_rowHeight")?))),
                        u.get(this, "margin")?,
                    ))) - (((u.number(u.get(this, "_rowHeight")?))
                        / (u.number(u.get(this, "_pow")?)))
                        * (u.number(u.get(this, "_delta")?))))
                        - (u.number(u.get(this, "_rowScroll")?)),
                ),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn go_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let max_pos: Value;
        if u.equals(u.get(this, "_dragY")?, u.get(this, "mouseY")?) {
            return Ok(Undefined);
        }
        let step = Number(f64::from(u.int(Number(
            (u.number(u.get(this, "_rowHeight")?)) / (u.number(u.get(this, "_pow")?)),
        ))));
        let snapped_y = Number(f64::from(u.int(Number(
            (f64::from(u.int(Number(
                ((u.number(u.get(this, "mouseY")?)) * (u.number(u.get(this, "scaleY")?)))
                    / (u.number(step)),
            )))) * (u.number(step)),
        ))));
        let drag_delta = Number(f64::from(u.int(Number(
            (f64::from(u.int(Number(
                ((u.number(u.get(this, "_dragY")?)) - (u.number(snapped_y))) / (u.number(step)),
            )))) * (u.number(step)),
        ))));
        if u.equals(drag_delta, Number(0.0)) {
            return Ok(Undefined);
        }
        u.set(this, "_dragY", snapped_y)?;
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
            max_pos = Number(
                (u.number(u.get(this, "_pow")?))
                    * (u.number(u.send(
                        u.class("Math")?,
                        "ceil",
                        &[u.plus(
                            Number(1.0),
                            Number(
                                (u.number(u.path(this, &["_dataProvider", "length"])?))
                                    - (u.number(u.get(this, "_rowCount")?)),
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
                max_pos,
                Comparison::Greater,
            ) {
                u.set(
                    this,
                    "scrollPosition",
                    u.send(u.class("Math")?, "max", &[max_pos, Number(0.0)])?,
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
        u.base_init(this, "scaleform.clik.controls.ScrollingList", &[])?;
        Ok(Undefined)
    }
}

pub mod scrolling_list_smooth_dynam {
    use super::*;
    pub const SCROLLING_LIST_SMOOTH_DYNAM: Panel = Panel {
        name: "scaleform.clik.controls.ScrollingListSmoothDynam",
        base: "scaleform.clik.controls.ScrollingListSmooth",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_maxScrollPosition", Kind::Uint),
            Field("_elementStep", Kind::Number),
            Field("_extraRows", Kind::Number),
            Field("_rowStep", Kind::Int),
            Read("rowStep", get_row_step),
            Write("rowStep", set_row_step),
            Method("draw", draw),
            Method("updateScrollBar", update_scroll_bar),
            Method("drawScrollBar", draw_scroll_bar),
            Method("calculateRendererTotal", calculate_renderer_total),
            Method("getMexScrollPosition", get_mex_scroll_position),
            Method("refreshData", refresh_data),
            Method("updateRenderers", update_renderers),
            Method("drawLayout", draw_layout),
            Method("calculateAdditionalRows", calculate_additional_rows),
            Method("calculateScrollStep", calculate_scroll_step),
        ],
        start: None,
        create: Some(build),
    };

    fn get_row_step(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_rowStep")?)))
    }

    fn set_row_step(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_rowStep", value)?;
        u.send(this, "invalidateSize", &[])?;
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
        if (u.truth(u.send(this, "isInvalid", &[u.text("scrollBar")])?))
            || (u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
        {
            u.send(this, "calculateAdditionalRows", &[])?;
        }
        u.base_send(
            this,
            "scaleform.clik.controls.ScrollingListSmooth",
            "draw",
            &[],
        )?;
        Ok(Undefined)
    }

    fn update_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let indicator: Value;
        let max_scroll: Value;
        if u.get(this, "_scrollBar")?.missing() {
            return Ok(Undefined);
        }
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
            max_scroll = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    Number(
                        (u.number(u.send(
                            u.class("Math")?,
                            "ceil",
                            &[u.path(this, &["_dataProvider", "length"])?],
                        )?)) - (u.number(u.get(this, "_rowCount")?)),
                    ),
                ],
            )?));
            u.set(
                this,
                "_maxScrollPosition",
                Number(
                    (u.number(u.plus(max_scroll, u.get(this, "_extraRows")?)))
                        * (u.number(u.get(this, "_pow")?)),
                ),
            )?;
            u.send(
                indicator,
                "setScrollProperties",
                &[
                    Number(
                        (u.number(u.get(this, "_rowCount")?)) * (u.number(u.get(this, "_pow")?)),
                    ),
                    Number(0.0),
                    u.get(this, "_maxScrollPosition")?,
                    u.get(this, "_pow")?,
                ],
            )?;
        }
        if u.compare(
            u.get(this, "_maxScrollPosition")?,
            Number(0.0),
            Comparison::Less,
        ) {
            u.set(this, "_lastDelta", Number(0.0))?;
            u.set(u.get(this, "_scrollBar")?, "position", Number(0.0))?;
        } else if u.compare(
            u.get(this, "_maxScrollPosition")?,
            u.path(this, &["_scrollBar", "position"])?,
            Comparison::Less,
        ) {
            u.set(this, "scrollPosition", u.get(this, "_maxScrollPosition")?)?;
            u.set(
                u.get(this, "_scrollBar")?,
                "position",
                u.get(this, "_maxScrollPosition")?,
            )?;
        }
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn draw_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_autoScrollBar")?)) {
            return Ok(Undefined);
        }
        let indicator = u.cast(
            u.get(this, "_scrollBar")?,
            u.class("scaleform.clik.controls.ScrollIndicator")?,
        );
        u.set(indicator, "rotation", Number(0.0))?;
        u.set(
            indicator,
            "x",
            u.plus(
                Number((u.number(u.get(this, "_width")?)) - (u.number(u.get(indicator, "width")?))),
                u.get(this, "margin")?,
            ),
        )?;
        u.set(indicator, "y", u.get(this, "margin")?)?;
        u.set(
            indicator,
            "height",
            if u.truth(u.get(this, "_mask")?) {
                Number(
                    (u.number(u.get(this, "height")?))
                        - ((u.number(u.get(this, "margin")?)) * (2.0)),
                )
            } else {
                Number(
                    (f64::from(u.int(Number((u.number(u.get(this, "_rowCount")?)) - (1.0)))))
                        * (u.number(u.get(this, "rowHeight")?)),
                )
            },
        )?;
        u.send(u.get(this, "_scrollBar")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn calculate_renderer_total(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer: Value;
        let needs_row_height = Flag(u.truth({
            let test = u.builtin(Builtin::IsNan, &[u.get(this, "_rowHeight")?])?;
            if !u.truth(test) {
                test
            } else {
                u.builtin(Builtin::IsNan, &[u.get(this, "_autoRowHeight")?])?
            }
        }));
        if u.truth(needs_row_height) {
            renderer = u.send(this, "createRenderer", &[Number(0.0)])?;
            if u.truth(needs_row_height) {
                u.set(this, "_autoRowHeight", u.get(renderer, "height")?)?;
            }
            u.send(this, "cleanUpRenderer", &[renderer])?;
        }
        u.set(
            this,
            "_rowCount",
            u.plus(
                Number(1.0),
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.get(this, "availableHeight")?))
                            / (u.number(
                                u.plus(u.get(this, "rowHeight")?, u.get(this, "_rowStep")?),
                            )),
                    )],
                )?,
            ),
        )?;
        u.set(this, "_totalRenderers", u.get(this, "_rowCount")?)?;
        u.set(this, "_toMove", Number(1.0))?;
        Ok(Number(f64::from(
            u.int(u.get(this, "_totalRenderers")?) as u32
        )))
    }

    fn get_mex_scroll_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let max_scroll = Number(f64::from(u.int(u.add(&[
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    Number(
                        (u.number(u.path(this, &["_dataProvider", "length"])?))
                            - (u.number(u.get(this, "_rowCount")?)),
                    ),
                ],
            )?,
            u.get(this, "_extraRows")?,
            Number(1.0),
        ]))));
        Ok(Number(f64::from(u.int(max_scroll))))
    }

    fn refresh_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let start_index = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                u.add(&[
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
                    u.get(this, "_extraRows")?,
                    Number(1.0),
                ]),
                u.get(this, "_scrollPosition")?,
            ],
        )?) as u32));
        let end_index = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                u.add(&[
                    start_index,
                    u.get(this, "_totalRenderers")?,
                    u.get(this, "_extraRows")?,
                    Number(1.0),
                ]),
            ],
        )?)));
        u.set(this, "_scrollPosition", start_index)?;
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
        u.send(this, "calculateScrollStep", &[])?;
        u.send(this, "updateRenderers", &[])?;
        Ok(Undefined)
    }

    fn update_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        let mut renderer: Value;

        let mut row_span: Value;
        let mut next_y = Number(0.0);
        if u.truth(u.get(this, "_renderers")?) {
            i = Number(0.0);

            while u.compare(
                i,
                u.path(this, &["_renderers", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                renderer = u.send(this, "getRendererAt", &[i])?;
                _ = u.cast(renderer, u.class("DisplayObject")?);
                u.set(
                    renderer,
                    "y",
                    Number(
                        (u.number(next_y))
                            - ((u.number(u.get(this, "_elementStep")?))
                                * (u.number(u.get(this, "_delta")?))),
                    ),
                )?;
                row_span = Number(u.number(u.plus(
                    u.get(u.cast(renderer, u.class("DisplayObject")?), "height")?,
                    u.get(this, "_rowStep")?,
                )));
                next_y = Number(f64::from(u.int(u.plus(next_y, row_span))));
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        Ok(Undefined)
    }

    fn draw_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let renderer_count = Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?) as u32
        ));
        let start_x =
            Number(u.number(u.plus(u.get(this, "margin")?, u.path(this, &["padding", "left"])?)));
        let data_invalid = Flag(u.truth(u.send(this, "isInvalid", &[u.text("data")])?));
        let mut i = Number(0.0);

        while u.compare(i, renderer_count, Comparison::Less) {
            u.iteration()?;
            renderer = u.send(this, "getRendererAt", &[i])?;
            u.set(renderer, "x", start_x)?;
            if !(u.truth(data_invalid)) {
                u.send(renderer, "validateNow", &[])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(this, "drawScrollBar", &[])?;
        Ok(Undefined)
    }

    fn calculate_additional_rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row_span: Value;
        u.set(this, "_extraRows", Number(0.0))?;
        let visible_rows = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.get(this, "availableHeight")?))
                    / (u.number(u.plus(u.get(this, "_rowHeight")?, u.get(this, "_rowStep")?))),
            )],
        )?)));
        let mut first_index = Number(f64::from(u.int(Number(
            ((u.number(u.path(this, &["_dataProvider", "length"])?)) - (u.number(visible_rows)))
                - (1.0),
        ))));
        if u.compare(first_index, Number(0.0), Comparison::Less) {
            first_index = Number(0.0);
        }
        let renderer = u.send(this, "createRenderer", &[Number(0.0)])?;
        let mut total_height = Number(0.0);
        let mut i = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0),
        ))));

        while u.compare(i, first_index, Comparison::GreaterEqual) {
            u.iteration()?;
            u.send(
                renderer,
                "setData",
                &[u.at(u.get(this, "_dataProvider")?, i)?],
            )?;
            u.send(renderer, "validateNow", &[])?;
            row_span = Number(u.number(u.plus(
                u.get(u.cast(renderer, u.class("DisplayObject")?), "height")?,
                u.get(this, "_rowStep")?,
            )));
            total_height = Number(f64::from(u.int(u.plus(total_height, row_span)) as u32));
            if u.compare(
                total_height,
                u.get(this, "availableHeight")?,
                Comparison::Greater,
            ) {
                u.set(
                    this,
                    "_extraRows",
                    u.plus(
                        u.get(this, "_extraRows")?,
                        if u.compare(
                            Number((u.number(total_height)) - (u.number(row_span))),
                            u.get(this, "availableHeight")?,
                            Comparison::Greater,
                        ) {
                            Number(1.0)
                        } else {
                            Number(
                                ((u.number(total_height))
                                    - (u.number(u.get(this, "availableHeight")?)))
                                    / (u.number(row_span)),
                            )
                        },
                    ),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        u.send(this, "cleanUpRenderer", &[renderer])?;
        Ok(Undefined)
    }

    fn calculate_scroll_step(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let first_height = Number(u.number(u.get(
            u.cast(
                u.at(u.get(this, "_renderers")?, Number(0.0))?,
                u.class("DisplayObject")?,
            ),
            "height",
        )?));
        let row_span = Number(f64::from(
            u.int(u.plus(first_height, u.get(this, "_rowStep")?)),
        ));
        u.set(
            this,
            "_elementStep",
            Number((u.number(row_span)) / (u.number(u.get(this, "_pow")?))),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_elementStep", Number(0.0))?;
        u.set(this, "_extraRows", Number(0.0))?;
        u.base_init(this, "scaleform.clik.controls.ScrollingListSmooth", &[])?;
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
        u.set(u.get(this, "defaultTextFormat")?, "italic", Flag(false))?;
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
        let mouse = u.send(
            u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[
                    u.path(this, &["stage", "mouseX"])?,
                    u.path(this, &["stage", "mouseY"])?,
                ],
            )?],
        )?;
        let corner = u.send(
            u.get(u.class("scaleform.clik.controls.ToolTip")?, "tipContainer")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[
                    u.path(this, &["stage", "stageWidth"])?,
                    u.path(this, &["stage", "stageHeight"])?,
                ],
            )?],
        )?;
        u.set(
            u.get(this, "_tip_content")?,
            "x",
            u.plus(u.get(mouse, "x")?, Number(20.0)),
        )?;
        u.set(
            u.get(this, "_tip_content")?,
            "y",
            u.plus(u.get(mouse, "y")?, Number(20.0)),
        )?;
        if u.compare(
            u.plus(
                u.path(this, &["_tip_content", "x"])?,
                u.path(this, &["_tip_content", "width"])?,
            ),
            u.get(corner, "x")?,
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_tip_content")?,
                "x",
                u.plus(
                    Number(
                        (u.number(u.get(mouse, "x")?))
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
            u.get(corner, "y")?,
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_tip_content")?,
                "y",
                Number(
                    ((u.number(u.get(mouse, "y")?))
                        - (u.number(u.path(this, &["_tip_content", "height"])?)))
                        - (4.0),
                ),
            )?;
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
            u.construct(u.class("Timer")?, &[Number(300.0), Number(1.0)])?,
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

pub mod top_menu_bar {
    use super::*;
    pub const TOP_MENU_BAR: Panel = Panel {
        name: "scaleform.clik.controls.TopMenuBar",
        base: "scaleform.clik.controls.ButtonBar",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_groupRenderers", Kind::Uint),
            Field("_groupMargin", Kind::Uint),
            Method("handleInput", handle_input),
            Method("getPrevIndex", get_prev_index),
            Method("getNextIndex", get_next_index),
            Method("updateRenderers", update_renderers),
            Method("handleButtonGroupChange", handle_button_group_change),
        ],
        start: None,
        create: Some(build),
    };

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
        let mut navigated = Flag(false);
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
                    new_index = Number(u.number(u.send(this, "getPrevIndex", &[])?));
                    navigated = Flag(true);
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
                    new_index = Number(u.number(u.send(this, "getNextIndex", &[])?));
                    navigated = Flag(true);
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
                    new_index = Number(u.number(u.send(this, "getPrevIndex", &[])?));
                    navigated = Flag(true);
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
                    new_index = Number(u.number(u.send(this, "getNextIndex", &[])?));
                    navigated = Flag(true);
                }
                break 'choice1;
            }
            if choice <= 4 {
                break 'choice1;
            }
        }
        if u.truth(navigated) {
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

    fn get_prev_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut i: Value;
        if !u.equals(u.get(this, "_selectedIndex")?, Number(0.0)) {
            i = Number(f64::from(
                u.int(Number((u.number(u.get(this, "_selectedIndex")?)) - (1.0))),
            ));

            while u.compare(i, Number(0.0), Comparison::GreaterEqual) {
                u.iteration()?;
                renderer = u.at(u.get(this, "_renderers")?, i)?;
                if u.truth(u.get(renderer, "enabled")?) {
                    return Ok(Number(u.number(i)));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
            }
        }
        Ok(Number(u.number(u.get(this, "_selectedIndex")?)))
    }

    fn get_next_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut i: Value;
        if !u.equals(
            u.get(this, "_selectedIndex")?,
            u.path(this, &["_renderers", "length"])?,
        ) {
            i = Number(f64::from(
                u.int(u.plus(u.get(this, "_selectedIndex")?, Number(1.0))),
            ));

            while u.compare(
                i,
                u.path(this, &["_renderers", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                renderer = u.at(u.get(this, "_renderers")?, i)?;
                if u.truth(u.get(renderer, "enabled")?) {
                    return Ok(Number(u.number(i)));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        Ok(Number(u.number(u.get(this, "_selectedIndex")?)))
    }

    fn update_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut last_index: Value;
        let mut renderer: Value;
        let mut is_new: Value;
        let mut j: Value;
        let mut extra_renderer: Value;
        let mut offset_x = Number(0.0);
        let mut offset_y = Number(0.0);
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
        let mut group_offset = Number(0.0);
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
                    u.add(&[
                        u.get(renderer, "width")?,
                        u.get(this, "_spacing")?,
                        offset_x,
                    ]),
                    Comparison::Greater,
                )) || (u.truth(u.get(this, "_maxFit")?))
                {
                    u.set(renderer, "y", Number(0.0))?;
                    u.set(renderer, "x", offset_x)?;
                    offset_x = Number(u.number(u.plus(
                        offset_x,
                        u.plus(u.get(renderer, "width")?, u.get(this, "_spacing")?),
                    )));
                    if !u.equals(
                        group_offset,
                        Number(
                            (f64::from(u.int(Number(
                                (u.number(u.plus(i, Number(1.0))))
                                    / (u.number(u.get(this, "_groupRenderers")?)),
                            )))) * (u.number(u.get(this, "_groupMargin")?)),
                        ),
                    ) {
                        group_offset = Number(f64::from(u.int(Number(
                            (f64::from(u.int(Number(
                                (u.number(u.plus(i, Number(1.0))))
                                    / (u.number(u.get(this, "_groupRenderers")?)),
                            )))) * (u.number(u.get(this, "_groupMargin")?)),
                        )) as u32));
                        offset_x = Number(u.number(u.plus(
                            offset_x,
                            Number(
                                (f64::from(u.int(Number(
                                    (u.number(u.plus(i, Number(1.0))))
                                        / (u.number(u.get(this, "_groupRenderers")?)),
                                )))) * (u.number(u.get(this, "_groupMargin")?)),
                            ),
                        )));
                    }
                } else {
                    overflow_index = Number(f64::from(u.int(i)));
                    renderer = Null;
                }
            } else if u.compare(
                u.get(this, "_height")?,
                u.add(&[
                    u.get(renderer, "height")?,
                    u.get(this, "_spacing")?,
                    offset_y,
                ]),
                Comparison::Greater,
            ) {
                u.set(renderer, "x", Number(0.0))?;
                u.set(renderer, "y", offset_y)?;
                offset_y = Number(u.number(u.plus(
                    offset_y,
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

    fn handle_button_group_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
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
        } else {
            u.set(this, "selectedIndex", Number(-1.0))?;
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_groupRenderers", Number(3.0))?;
        u.set(this, "_groupMargin", Number(210.0))?;
        u.base_init(this, "scaleform.clik.controls.ButtonBar", &[])?;
        Ok(Undefined)
    }
}
