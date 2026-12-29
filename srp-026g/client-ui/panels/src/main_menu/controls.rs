use super::*;

pub mod button_bar_select {
    use super::*;
    pub const BUTTON_BAR_SELECT: Panel = Panel {
        name: "survarium.controls.ButtonBarSelect",
        base: "scaleform.clik.controls.ButtonBar",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_focusIndex", Kind::Int),
            Write("focusIndex", set_focus_index),
            Method("changeFocus", change_focus),
            Write("selectedIndex", set_selected_index),
            Method("handleInput", handle_input),
        ],
        start: None,
        create: Some(build),
    };

    fn set_focus_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        if u.equals(value, u.get(this, "_focusIndex")?) {
            return Ok(Undefined);
        }
        let last_focus_index = Number(f64::from(u.int(u.get(this, "_focusIndex")?)));
        let mut renderer = u.cast(
            u.at(u.get(this, "_renderers")?, last_focus_index)?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if u.truth(renderer) {
            u.set(renderer, "displayFocus", Flag(false))?;
        }
        u.set(this, "_focusIndex", value)?;
        renderer = u.cast(
            u.at(u.get(this, "_renderers")?, u.get(this, "_focusIndex")?)?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if u.truth(renderer) {
            u.set(renderer, "displayFocus", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_focused")?)) {
            u.set(this, "focusIndex", u.get(this, "selectedIndex")?)?;
        }
        Ok(Undefined)
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        if u.equals(value, u.get(this, "_selectedIndex")?) {
            return Ok(Undefined);
        }
        let last_index = Number(f64::from(u.int(u.get(this, "_selectedIndex")?)));
        let mut renderer = u.cast(
            u.at(u.get(this, "_renderers")?, last_index)?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if u.truth(renderer) {
            u.set(renderer, "selected", Flag(false))?;
        }
        u.set(this, "_selectedIndex", value)?;
        u.set(this, "focusIndex", value)?;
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
                    last_index,
                    u.at(
                        u.get(this, "_dataProvider")?,
                        u.get(this, "_selectedIndex")?,
                    )?,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let mut next_index = Number(f64::NAN);
        if u.truth(u.get(event, "handled")?) {
            return Ok(Undefined);
        }
        let renderer = u.cast(
            u.at(u.get(this, "_renderers")?, u.get(this, "_focusIndex")?)?,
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
        let mut next_index_valid = Flag(false);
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
                    next_index = Number((u.number(u.get(this, "_focusIndex")?)) - (1.0));
                    next_index_valid = Flag(true);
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
                    next_index = Number(u.number(u.plus(u.get(this, "_focusIndex")?, Number(1.0))));
                    next_index_valid = Flag(true);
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
                    next_index = Number((u.number(u.get(this, "_focusIndex")?)) - (1.0));
                    next_index_valid = Flag(true);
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
                    next_index = Number(u.number(u.plus(u.get(this, "_focusIndex")?, Number(1.0))));
                    next_index_valid = Flag(true);
                }
                break 'choice1;
            }
            if choice <= 4 {
                break 'choice1;
            }
        }
        if u.truth(next_index_valid) {
            next_index = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            Number((u.number(u.path(this, &["_dataProvider", "length"])?)) - (1.0)),
                            next_index,
                        ],
                    )?,
                ],
            )?));
            if !u.equals(next_index, u.get(this, "_focusIndex")?) {
                u.set(this, "focusIndex", next_index)?;
                u.set(event, "handled", Flag(true))?;
            }
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_focusIndex", Number(1.0))?;
        u.base_init(this, "scaleform.clik.controls.ButtonBar", &[])?;
        Ok(Undefined)
    }
}

pub mod list_item_renderer_styled {
    use super::*;
    pub const LIST_ITEM_RENDERER_STYLED: Panel = Panel {
        name: "survarium.controls.ListItemRendererStyled",
        base: "survarium.controls.ListItemNoFocusable",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("styleSheet", Kind::Reference),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.controls.ListItemNoFocusable",
            "configUI",
            &[],
        )?;
        u.set(this, "displayFocus", Flag(false))?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "textField")?,
            "styleSheet",
            u.get(this, "styleSheet")?,
        )?;
        u.base_send(
            this,
            "survarium.controls.ListItemNoFocusable",
            "updateText",
            &[],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.ListItemNoFocusable", &[])?;
        u.set(
            this,
            "styleSheet",
            u.construct(u.class("StyleSheet")?, &[])?,
        )?;
        let mut style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#FFFFFF"))?;
        u.set(style, "fontSize", Number(11.5))?;
        u.send(
            u.get(this, "styleSheet")?,
            "setStyle",
            &[u.text("white"), style],
        )?;
        style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#F4B717"))?;
        u.set(style, "fontSize", Number(11.5))?;
        u.send(
            u.get(this, "styleSheet")?,
            "setStyle",
            &[u.text("yellow"), style],
        )?;
        style = u.construct(u.class("Object")?, &[])?;
        u.set(style, "color", u.text("#A97E0E"))?;
        u.set(style, "fontSize", Number(11.5))?;
        u.send(
            u.get(this, "styleSheet")?,
            "setStyle",
            &[u.text("dark_yellow"), style],
        )?;
        Ok(Undefined)
    }
}

pub mod option_stepper_cyclic {
    use super::*;
    pub const OPTION_STEPPER_CYCLIC: Panel = Panel {
        name: "survarium.controls.OptionStepperCyclic",
        base: "scaleform.clik.controls.OptionStepper",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("glow", Kind::Reference),
            Field("_cyclic", Kind::Boolean),
            Field("_label", Kind::String),
            Field("textField2", Kind::Reference),
            Method("blink", blink),
            Read("cyclic", get_cyclic),
            Write("cyclic", set_cyclic),
            Method("configUI", config_ui),
            Write("enabled", set_enabled),
            Method("handleInput", handle_input),
            Method("arrows", arrows),
            Write("selectedIndex", set_selected_index),
            Write("label", set_label),
            Read("label", get_label),
            Method("draw", draw),
            Method("updateLabel", update_label),
        ],
        start: None,
        create: Some(build),
    };

    fn blink(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "glow")?) {
            u.send(u.get(this, "glow")?, "gotoAndPlay", &[Number(2.0)])?;
        }
        Ok(Undefined)
    }

    fn get_cyclic(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_cyclic")?)))
    }

    fn set_cyclic(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_cyclic", Flag(false))?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.OptionStepper",
            "configUI",
            &[],
        )?;
        if !(u.truth(u.get(this, "_constraintsDisabled")?)) {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textField2"),
                    u.get(this, "textField2")?,
                    Number(2.0),
                ],
            )?;
        }
        u.send(this, "arrows", &[u.get(this, "_newSelectedIndex")?])?;
        Ok(Undefined)
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.controls.OptionStepper",
            "enabled",
            value,
        )?;
        u.set(this, "mouseEnabled", Flag(true))?;
        u.send(this, "arrows", &[u.get(this, "_newSelectedIndex")?])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.truth(u.get(this, "enabled")?) {
            u.base_send(
                this,
                "scaleform.clik.controls.OptionStepper",
                "handleInput",
                &[event],
            )?;
        }
        Ok(Undefined)
    }

    fn arrows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(u.get(this, "nextBtn")?, "enabled", {
            let test = u.get(this, "enabled")?;
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.plus(index, Number(1.0)),
                    u.path(this, &["dataProvider", "length"])?,
                    Comparison::Less,
                ))
            }
        })?;
        u.set(u.get(this, "prevBtn")?, "enabled", {
            let test = u.get(this, "enabled")?;
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(index, Number(0.0), Comparison::Greater))
            }
        })?;
        Ok(Undefined)
    }

    fn set_selected_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        if (!u.equals(u.get(this, "_selectedIndex")?, Number(-1.0)))
            && (!u.equals(u.get(this, "_selectedIndex")?, value))
        {
            u.send(this, "blink", &[])?;
        }
        u.base_set(
            this,
            "scaleform.clik.controls.OptionStepper",
            "selectedIndex",
            value,
        )?;
        u.send(this, "arrows", &[value])?;
        u.send(this, "updateLabel", &[])?;
        Ok(Undefined)
    }

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_label", value)?;
        u.send(this, "updateLabel", &[])?;
        Ok(Undefined)
    }

    fn get_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_label")?, Kind::String))
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("selectedIndex")])?) {
            u.send(this, "updateSelectedIndex", &[])?;
        }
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
            u.send(this, "invalidate", &[u.text("data")])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "refreshData", &[])?;
        }
        Ok(Undefined)
    }

    fn update_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "textField")?.missing() {
            u.set(u.get(this, "textField")?, "text", u.get(this, "_label")?)?;
        }
        if u.get(this, "selectedItem")?.missing() {
            return Ok(Undefined);
        }
        if !u.get(this, "textField2")?.missing() {
            u.set(
                u.get(this, "textField2")?,
                "text",
                u.send(this, "itemToLabel", &[u.get(this, "selectedItem")?])?,
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_label", u.text("defLabel"))?;
        u.base_init(this, "scaleform.clik.controls.OptionStepper", &[])?;
        u.set(this, "_selectedIndex", Number(-1.0))?;
        Ok(Undefined)
    }
}

pub mod profile_tip_renderer {
    use super::*;
    pub const PROFILE_TIP_RENDERER: Panel = Panel {
        name: "survarium.controls.ProfileTipRenderer",
        base: "scaleform.clik.controls.TipRenderer",
        interfaces: &[],
        shared: &[
            Field("PADDING", Kind::Number),
            Field("GUTTER", Kind::Number),
            Field("EDGE", Kind::Uint),
            Field("FILL", Kind::Uint),
            Field("SIGN_GAP", Kind::Number),
            Method("signOf", sign_of),
        ],
        instance: &[
            Field("textField", Kind::Reference),
            Field("spriteAnchor", Kind::Reference),
            Field("_icon", Kind::Reference),
            Field("frame", Kind::Reference),
            Field("parts", Kind::Reference),
            Method("lineField", line_field),
            Method("invalidateData", invalidate_data),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn sign_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let line = u.coerce(Value::arg(args, 0), Kind::String);

        let sign = u.coerce(u.send(line, "charAt", &[Number(0.0)])?, Kind::String);
        Ok(u.coerce(
            if ((u.equals(sign, u.text("+"))) || (u.equals(sign, u.text("-"))))
                && (u.equals(u.send(line, "charAt", &[Number(1.0)])?, u.text(" ")))
            {
                sign
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn line_field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);

        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(
            field,
            "embedFonts",
            u.path(this, &["textField", "embedFonts"])?,
        )?;
        u.set(
            field,
            "antiAliasType",
            u.path(this, &["textField", "antiAliasType"])?,
        )?;
        u.set(field, "filters", u.path(this, &["textField", "filters"])?)?;
        u.set(
            field,
            "defaultTextFormat",
            u.path(this, &["textField", "defaultTextFormat"])?,
        )?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "mouseEnabled", Flag(false))?;
        u.set(
            field,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(field, "text", text)?;
        u.send(this, "addChild", &[field])?;
        u.send(u.get(this, "parts")?, "push", &[field])?;
        Ok(field)
    }

    fn invalidate_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut part: Value;

        let mut sign: Value;

        let mut line: Value;
        let mut at: Value;

        {
            let iteration_values = u.get(this, "parts")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                part = u.at(iteration_values, key_of)?;
                u.send(this, "removeChild", &[part])?;
            }
        }
        u.set(this, "parts", u.list(&[]))?;
        let format = u.path(this, &["textField", "defaultTextFormat"])?;
        u.set(format, "align", u.get(u.class("TextFormatAlign")?, "LEFT")?)?;
        u.set(u.get(this, "textField")?, "defaultTextFormat", format)?;
        let icon = Flag(u.is(
            u.path(this, &["_data", "icon"])?,
            u.class("survarium.core.Icon")?,
        ));
        if u.truth(icon) {
            u.send(
                u.get(this, "_icon")?,
                "applyImage",
                &[u.path(this, &["_data", "icon"])?],
            )?;
        }
        u.set(u.get(this, "spriteAnchor")?, "visible", icon)?;
        u.set(
            u.get(this, "spriteAnchor")?,
            "x",
            u.get(u.class("survarium.controls.ProfileTipRenderer")?, "PADDING")?,
        )?;
        u.set(
            u.get(this, "spriteAnchor")?,
            "y",
            u.get(u.class("survarium.controls.ProfileTipRenderer")?, "PADDING")?,
        )?;
        let left = Number(u.number(u.plus(
            u.get(u.class("survarium.controls.ProfileTipRenderer")?, "PADDING")?,
            if u.truth(icon) {
                u.plus(
                    u.path(this, &["spriteAnchor", "width"])?,
                    u.get(u.class("survarium.controls.ProfileTipRenderer")?, "PADDING")?,
                )
            } else {
                Number(0.0)
            },
        )));
        let lines = u.send(
            u.string(u.path(this, &["_data", "name"])?),
            "split",
            &[u.text("\x0a")],
        )?;
        let signs = u.list(&[]);
        let mut column = Number(0.0);
        let mut i = Number(0.0);
        while u.compare(i, u.get(lines, "length")?, Comparison::Less) {
            u.iteration()?;
            sign = u.coerce(
                u.send(
                    u.class("survarium.controls.ProfileTipRenderer")?,
                    "signOf",
                    &[u.at(lines, i)?],
                )?,
                Kind::String,
            );
            u.send(
                signs,
                "push",
                &[if sign.missing() {
                    Null
                } else {
                    u.send(this, "lineField", &[sign])?
                }],
            )?;
            if !sign.missing() {
                u.put(
                    lines,
                    i,
                    u.send(u.string(u.at(lines, i)?), "substr", &[Number(2.0)])?,
                )?;
                column = Number(u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[column, u.get(u.at(signs, i)?, "textWidth")?],
                )?));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if u.compare(column, Number(0.0), Comparison::Greater) {
            column = Number(u.number(u.plus(
                column,
                u.get(
                    u.class("survarium.controls.ProfileTipRenderer")?,
                    "SIGN_GAP",
                )?,
            )));
        }
        let mut right = Number(u.number(left));
        let mut y =
            Number(u.number(u.get(u.class("survarium.controls.ProfileTipRenderer")?, "PADDING")?));
        i = Number(0.0);
        while u.compare(i, u.get(lines, "length")?, Comparison::Less) {
            u.iteration()?;
            line = if u.equals(i, Number(0.0)) {
                u.get(this, "textField")?
            } else {
                u.send(this, "lineField", &[u.at(lines, i)?])?
            };
            if u.equals(i, Number(0.0)) {
                u.set(u.get(this, "textField")?, "text", u.at(lines, Number(0.0))?)?;
            }
            at = Number(u.number(if u.at(signs, i)?.missing() {
                left
            } else {
                u.plus(left, column)
            }));
            u.set(
                line,
                "x",
                Number(
                    (u.number(at))
                        - (u.number(
                            u.get(u.class("survarium.controls.ProfileTipRenderer")?, "GUTTER")?,
                        )),
                ),
            )?;
            u.set(
                line,
                "y",
                Number(
                    (u.number(y))
                        - (u.number(
                            u.get(u.class("survarium.controls.ProfileTipRenderer")?, "GUTTER")?,
                        )),
                ),
            )?;
            if !u.at(signs, i)?.missing() {
                u.set(
                    u.at(signs, i)?,
                    "x",
                    Number(
                        (u.number(u.plus(
                            left,
                            Number(
                                (((u.number(column))
                                    - (u.number(u.get(
                                        u.class("survarium.controls.ProfileTipRenderer")?,
                                        "SIGN_GAP",
                                    )?)))
                                    - (u.number(u.get(u.at(signs, i)?, "textWidth")?)))
                                    / (2.0),
                            ),
                        ))) - (u.number(
                            u.get(u.class("survarium.controls.ProfileTipRenderer")?, "GUTTER")?,
                        )),
                    ),
                )?;
                u.set(u.at(signs, i)?, "y", u.get(line, "y")?)?;
            }
            right = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[right, u.plus(at, u.get(line, "textWidth")?)],
            )?));
            y = Number(u.number(u.plus(y, u.get(line, "textHeight")?)));
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let frame_width = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[u.plus(
                right,
                u.get(u.class("survarium.controls.ProfileTipRenderer")?, "PADDING")?,
            )],
        )?));
        let frame_height = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[u.plus(
                y,
                u.get(u.class("survarium.controls.ProfileTipRenderer")?, "PADDING")?,
            )],
        )?));
        u.send(u.path(this, &["frame", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["frame", "graphics"])?,
            "beginFill",
            &[u.get(u.class("survarium.controls.ProfileTipRenderer")?, "EDGE")?],
        )?;
        u.send(
            u.path(this, &["frame", "graphics"])?,
            "drawRect",
            &[Number(0.0), Number(0.0), frame_width, frame_height],
        )?;
        u.send(
            u.path(this, &["frame", "graphics"])?,
            "beginFill",
            &[u.get(u.class("survarium.controls.ProfileTipRenderer")?, "FILL")?],
        )?;
        u.send(
            u.path(this, &["frame", "graphics"])?,
            "drawRect",
            &[
                Number(1.0),
                Number(1.0),
                Number((u.number(frame_width)) - (2.0)),
                Number((u.number(frame_height)) - (2.0)),
            ],
        )?;
        u.send(u.path(this, &["frame", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PADDING", Number(6.0))?;
        u.set(this, "GUTTER", Number(2.0))?;
        u.set(this, "EDGE", Number(10066329.0))?;
        u.set(this, "FILL", Number(132100.0))?;
        u.set(this, "SIGN_GAP", Number(4.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "parts", u.list(&[]))?;
        u.base_init(this, "scaleform.clik.controls.TipRenderer", &[])?;
        u.set(
            this,
            "_icon",
            u.construct(u.class("survarium.core.Icon")?, &[])?,
        )?;
        u.send(
            u.get(this, "spriteAnchor")?,
            "addChild",
            &[u.get(this, "_icon")?],
        )?;
        u.send(this, "removeChildAt", &[Number(0.0)])?;
        u.set(this, "frame", u.construct(u.class("Shape")?, &[])?)?;
        u.send(this, "addChildAt", &[u.get(this, "frame")?, Number(0.0)])?;
        u.set(this, "scale9Grid", Null)?;
        u.set(u.get(this, "textField")?, "multiline", Flag(false))?;
        u.set(u.get(this, "textField")?, "wordWrap", Flag(false))?;
        u.set(
            u.get(this, "textField")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        Ok(Undefined)
    }
}

pub mod tile_list_fosused {
    use super::*;
    pub const TILE_LIST_FOSUSED: Panel = Panel {
        name: "survarium.controls.TileListFosused",
        base: "scaleform.clik.controls.TileList",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("overIndex", Kind::Int),
            Field("_lastIndex", Kind::Int),
            Method("configUI", config_ui),
            Method("newIndex", new_index),
            Method("changeFocus", change_focus),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.TileList", "configUI", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                u.get(this, "newIndex")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OUT")?,
                u.get(this, "newIndex")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn new_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.is(
            u.get(event, "target")?,
            u.class("scaleform.clik.interfaces.IListItemRenderer")?,
        ) {
            u.set(this, "overIndex", u.path(event, &["target", "index"])?)?;
        }
        if u.equals(
            u.get(event, "type")?,
            u.get(u.class("MouseEvent")?, "MOUSE_OUT")?,
        ) {
            u.set(this, "overIndex", Number(-1.0))?;
        }
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut last_renderer = Null;
        let renderer: Value;
        let skip_focus = Flag(false);
        if (u.compare(u.get(this, "focused")?, Number(0.0), Comparison::Greater))
            && (!u.equals(u.get(this, "overIndex")?, Number(-1.0)))
        {
            renderer = u.send(
                this,
                "getRendererAt",
                &[u.get(this, "overIndex")?, u.get(this, "_scrollPosition")?],
            )?;
            u.set(this, "_selectedIndex", u.get(this, "overIndex")?)?;
            if (!u.equals(u.get(this, "_lastIndex")?, Number(-1.0)))
                && (!u.equals(u.get(this, "overIndex")?, u.get(this, "_lastIndex")?))
            {
                last_renderer = u.send(
                    this,
                    "getRendererAt",
                    &[u.get(this, "_lastIndex")?, u.get(this, "_scrollPosition")?],
                )?;
            }
        } else {
            renderer = u.send(
                this,
                "getRendererAt",
                &[
                    u.get(this, "_selectedIndex")?,
                    u.get(this, "_scrollPosition")?,
                ],
            )?;
        }
        if !last_renderer.missing() {
            u.set(last_renderer, "selected", Flag(false))?;
            u.set(last_renderer, "displayFocus", Flag(false))?;
            u.send(last_renderer, "validateNow", &[])?;
        }
        if !renderer.missing() {
            if (u.compare(u.get(this, "focused")?, Number(0.0), Comparison::Greater))
                && (!(u.truth(skip_focus)))
            {
                u.set(renderer, "displayFocus", Flag(true))?;
                u.set(renderer, "selected", Flag(true))?;
                u.send(renderer, "validateNow", &[])?;
            } else {
                if !(u.truth(skip_focus)) {
                    u.set(this, "_lastIndex", u.get(renderer, "index")?)?;
                }
                u.set(renderer, "selected", Flag(false))?;
                u.set(renderer, "displayFocus", Flag(false))?;
                u.send(renderer, "validateNow", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_lastIndex", Number(-1.0))?;
        u.base_init(this, "scaleform.clik.controls.TileList", &[])?;
        Ok(Undefined)
    }
}
