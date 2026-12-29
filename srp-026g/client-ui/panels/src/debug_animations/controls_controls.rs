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

pub mod tool_tip {
    use super::*;
    pub const TOOL_TIP: Panel = Panel {
        name: "scaleform.clik.controls.ToolTip",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["scaleform.clik.interfaces.IToolTip"],
        shared: &[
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

        if ((u.truth(u.get(this, "_inspector")?)) && (u.equals(value, u.text(""))))
            || (u.equals(value, u.text("")))
        {
            return Ok(Undefined);
        }
        let class_ref = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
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
                u.get(u.class("Event")?, "REMOVED")?,
                u.get(this, "handleDeleted")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("removedFromStage"),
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
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) && u.get(this, "_data")?.missing()
        {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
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
                u.get(this, "stage")?,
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
                u.get(this, "stage")?,
                "addChild",
                &[u.get(this, "_tip_content")?],
            )?;
            u.set(u.get(this, "_tip_content")?, "mouseEnabled", Flag(false))?;
            u.set(u.get(this, "_tip_content")?, "mouseChildren", Flag(false))?;
        }
        u.set(
            u.get(this, "_tip_content")?,
            "x",
            u.path(this, &["stage", "mouseX"])?,
        )?;
        u.set(
            u.get(this, "_tip_content")?,
            "y",
            Number(
                (u.number(u.path(this, &["stage", "mouseY"])?))
                    - (u.number(u.path(this, &["_tip_content", "height"])?)),
            ),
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
                && (u.truth(u.get(this, "stage")?))
                && u.truth(u.send(
                    u.get(this, "stage")?,
                    "contains",
                    &[u.get(this, "_tip_content")?],
                )?)
            {
                u.send(
                    u.get(this, "stage")?,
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
            && (u.truth(u.get(this, "stage")?))
            && (u.truth(u.send(
                u.get(this, "stage")?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?))
        {
            u.send(
                u.get(this, "stage")?,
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
                u.get(this, "stage")?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?)
        {
            u.send(
                u.get(this, "stage")?,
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
