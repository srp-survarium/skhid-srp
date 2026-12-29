use super::*;

pub mod option_slider {
    use super::*;
    pub const OPTION_SLIDER: Panel = Panel {
        name: "survarium.menu.OptionSlider",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textField", Kind::Reference),
            Field("textFieldValue", Kind::Reference),
            Field("slider", Kind::Reference),
            Field("checkBox", Kind::Reference),
            Field("_defaultValue", Kind::Number),
            Field("_editable", Kind::Boolean),
            Read("editable", get_editable),
            Write("editable", set_editable),
            Method("onRender", on_render),
            Method("onTextFocusOut", on_text_focus_out),
            Method("onTextInput", on_text_input),
            Method("onSliderThumbClick", on_slider_thumb_click),
            Method("resetScreenAdjust", reset_screen_adjust),
            Write("defaultValue", set_default_value),
            Read("selectedIndex", get_selected_index),
            Write("label", set_label),
            Read("value", get_value),
            Write("dataProvider", set_data_provider),
            Write("selectedIndex", set_selected_index),
            Method("onSliderChange", on_slider_change),
        ],
        start: None,
        create: Some(build),
    };

    fn get_editable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_editable")?)))
    }

    fn set_editable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_editable")?) {
            return Ok(Undefined);
        }
        u.set(this, "_editable", value)?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRender")?,
            ],
        )?;
        u.set(
            u.get(this, "textFieldValue")?,
            "type",
            if u.truth(u.get(this, "_editable")?) {
                u.get(u.class("TextFieldType")?, "INPUT")?
            } else {
                u.get(u.class("TextFieldType")?, "DYNAMIC")?
            },
        )?;
        u.set(
            u.get(this, "textFieldValue")?,
            "selectable",
            u.set(
                u.get(this, "textFieldValue")?,
                "tabEnabled",
                u.set(
                    u.get(this, "textFieldValue")?,
                    "mouseEnabled",
                    u.get(this, "_editable")?,
                )?,
            )?,
        )?;
        if u.truth(u.get(this, "_editable")?) {
            u.set(u.get(this, "textFieldValue")?, "maxChars", Number(4.0))?;
            u.set(u.get(this, "textFieldValue")?, "restrict", u.text("0-9 ."))?;
            u.send(
                u.get(this, "textFieldValue")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "onTextInput")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "textFieldValue")?,
                "addEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                    u.get(this, "onTextFocusOut")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        } else {
            u.send(
                u.get(this, "textFieldValue")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "onTextInput")?,
                ],
            )?;
            u.send(
                u.get(this, "textFieldValue")?,
                "removeEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                    u.get(this, "onTextFocusOut")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_text_focus_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "selectedIndex",
            u.path(this, &["slider", "position"])?,
        )?;
        Ok(Undefined)
    }

    fn on_text_input(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut value = Number(
            (u.number(u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (u.number(u.path(this, &["textFieldValue", "text"])?)) / (0.01),
                )],
            )?)) * (0.01),
        );
        value = Number(u.number(
            if u.compare(
                value,
                u.path(this, &["slider", "maximum"])?,
                Comparison::Less,
            ) {
                value
            } else {
                u.path(this, &["slider", "maximum"])?
            },
        ));
        value = Number(u.number(
            if u.compare(
                value,
                u.path(this, &["slider", "minimum"])?,
                Comparison::Greater,
            ) {
                value
            } else {
                u.path(this, &["slider", "minimum"])?
            },
        ));
        u.set(u.get(this, "slider")?, "position", value)?;
        u.send(u.get(this, "slider")?, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn on_slider_thumb_click(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn reset_screen_adjust(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.equals(
            u.path(this, &["slider", "value"])?,
            u.get(this, "_defaultValue")?,
        ) {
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
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "round",
                    &[Number((u.number(value)) / (0.01))],
                )?)) * (0.01),
            ),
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
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "round",
                    &[Number((u.number(u.get(value, "snapInterval")?)) / (0.01))],
                )?)) * (0.01),
            ),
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
        let mut value = Number(u.number(Value::arg(args, 0)));
        if u.truth(u.get(this, "slider")?) {
            value = Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "round",
                    &[Number((u.number(value)) / (0.01))],
                )?)) * (0.01),
            );
            u.set(u.get(this, "slider")?, "position", value)?;
            u.send(u.get(this, "slider")?, "invalidateData", &[])?;
        }
        if u.truth(u.get(this, "textFieldValue")?) {
            u.set(
                u.get(this, "textFieldValue")?,
                "text",
                u.send(u.path(this, &["slider", "position"])?, "toString", &[])?,
            )?;
        }
        Ok(Undefined)
    }

    fn on_slider_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "textFieldValue")?,
            "text",
            u.send(u.path(this, &["slider", "position"])?, "toString", &[])?,
        )?;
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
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
