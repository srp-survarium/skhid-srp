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
        let mut v_max = Number(0.0);

        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.compare(
                u.get(u.at(u.get(this, "_renderers")?, i)?, "width")?,
                v_max,
                Comparison::Greater,
            ) {
                v_max = Number(f64::from(
                    u.int(u.get(u.at(u.get(this, "_renderers")?, i)?, "width")?),
                ));
            }
            i = Number((u.number(i)) + 1.0);
        }
        Ok(Number(f64::from(u.int(v_max))))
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
        let mut c: Value;
        let mut renderer: Value;
        let mut is_new: Value;
        let mut j: Value;
        let mut rend: Value;
        let mut w = Number(0.0);
        let mut h = Number(0.0);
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
                c = Number(f64::from(u.int(Number(
                    (u.number(u.path(this, &["_renderers", "length"])?)) - (1.0),
                ))));
                if u.truth(u.send(
                    u.get(this, "container")?,
                    "contains",
                    &[u.at(u.get(this, "_renderers")?, c)?],
                )?) {
                    u.send(
                        u.get(this, "container")?,
                        "removeChild",
                        &[u.at(u.get(this, "_renderers")?, c)?],
                    )?;
                }
                u.send(
                    u.get(this, "_renderers")?,
                    "splice",
                    &[
                        {
                            let prior = c;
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
                    u.add(&[u.get(renderer, "width")?, u.get(this, "_spacing")?, w]),
                    Comparison::Greater,
                )) || (u.truth(u.get(this, "_maxFit")?))
                {
                    u.set(renderer, "y", Number(0.0))?;
                    u.set(renderer, "x", w)?;
                    w = Number(u.number(u.plus(
                        w,
                        u.plus(u.get(renderer, "width")?, u.get(this, "_spacing")?),
                    )));
                } else {
                    overflow_index = Number(f64::from(u.int(i)));
                    renderer = Null;
                }
            } else if u.compare(
                u.get(this, "_height")?,
                u.add(&[u.get(renderer, "height")?, u.get(this, "_spacing")?, h]),
                Comparison::Greater,
            ) {
                u.set(renderer, "x", Number(0.0))?;
                u.set(renderer, "y", h)?;
                h = Number(u.number(u.plus(
                    h,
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
                rend = u.at(u.get(this, "_renderers")?, j)?;
                if u.truth(rend) {
                    if u.truth(u.send(u.get(this, "container")?, "contains", &[rend])?) {
                        u.send(u.get(this, "container")?, "removeChild", &[rend])?;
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
        let states = u.list(args.get(0..).unwrap_or_default());

        let only_state: Value;
        let mut this_state: Value;
        if u.equals(u.get(states, "length")?, Number(1.0)) {
            only_state = u.coerce(
                u.send(u.at(states, Number(0.0))?, "toString", &[])?,
                Kind::String,
            );
            if (!u.equals(u.get(this, "state")?, only_state))
                && (u.truth(u.at(u.get(this, "_labelHash")?, only_state)?))
            {
                u.set(this, "state", u.set(this, "_newFrame", only_state)?)?;
                u.send(this, "invalidateState", &[])?;
            }
            return Ok(Undefined);
        }
        let l = Number(f64::from(u.int(u.get(states, "length")?) as u32));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            this_state = u.coerce(u.send(u.at(states, i)?, "toString", &[])?, Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, this_state)?) {
                u.set(this, "state", u.set(this, "_newFrame", this_state)?)?;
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
            Method("setPlaybackValue", set_playback_value),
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

    fn set_playback_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        value = Number(u.number(u.send(this, "lockValue", &[value])?));
        if !u.equals(value, u.get(this, "_value")?) {
            u.set(this, "_value", value)?;
            if !(u.truth(u.get(this, "_invalid")?)) {
                u.send(this, "invalidateData", &[])?;
            }
        }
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
