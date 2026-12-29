use super::*;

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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_autoSize", u.text("none"))?;
        u.set(this, "state", u.text("default"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}
