use super::*;

pub mod font_debug_control {
    use super::*;
    pub const FONT_DEBUG_CONTROL: Panel = Panel {
        name: "survarium.debug.FontDebugControl",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("_field", Kind::Reference),
            Field("_fieldSize", Kind::Reference),
            Field("_id", Kind::Reference),
            Field("textFields", Kind::Reference),
            Method("updateFieldSize", update_field_size),
            Method("addTextField", add_text_field),
        ],
        instance: &[
            Field("stepper", Kind::Reference),
            Field("reset", Kind::Reference),
            Method("configUI", config_ui),
            Method("updateFields", update_fields),
            Method("resetFields", reset_fields),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn update_field_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let mut owner0: Value;
        let mut i: Value;
        let mut field: Value;
        let mut format: Value;
        {
            let iteration_values = u.get(this, "_field")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                owner0 = key_of;
                i = Number(0.0);

                while u.compare(
                    i,
                    u.get(u.at(u.get(this, "_field")?, owner0)?, "length")?,
                    Comparison::Less,
                ) {
                    u.iteration()?;
                    field = u.cast(
                        u.at(owner0, u.at(u.at(u.get(this, "_field")?, owner0)?, i)?)?,
                        u.class("TextField")?,
                    );
                    if !(u.truth(field)) {
                        return Ok(Undefined);
                    }
                    format = u.send(field, "getTextFormat", &[])?;
                    u.set(
                        format,
                        "size",
                        u.plus(
                            u.at(u.get(this, "_fieldSize")?, owner0)?,
                            u.get(
                                u.cast(
                                    u.get(event, "target")?,
                                    u.class("scaleform.clik.controls.NumericStepper")?,
                                ),
                                "value",
                            )?,
                        ),
                    )?;
                    u.send(field, "setTextFormat", &[format])?;
                    u.set(field, "defaultTextFormat", format)?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
        }
        Ok(Undefined)
    }

    fn add_text_field(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "reset")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "resetFields")?],
        )?;
        u.send(
            u.get(this, "stepper")?,
            "addEventListener",
            &[
                u.text("clikIndexChange"),
                u.get(
                    u.class("survarium.debug.FontDebugControl")?,
                    "updateFieldSize",
                )?,
            ],
        )?;
        u.send(
            u.get(this, "stepper")?,
            "addEventListener",
            &[u.text("clikIndexChange"), u.get(this, "updateFields")?],
        )?;
        u.set(u.get(this, "stepper")?, "stepSize", Number(1.0))?;
        u.set(u.get(this, "stepper")?, "maximum", Number(20.0))?;
        Ok(Undefined)
    }

    fn update_fields(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let mut font_size: Value;
        let mut field: Value;
        let mut row = Number(f64::from(u.int(Number(1.0)) as u32));
        {
            let iteration_values =
                u.get(u.class("survarium.debug.FontDebugControl")?, "textFields")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = key_of;
                font_size = Number(f64::from(u.int(u.cast(key, u.class("int")?))));
                if !(u.truth(u.at(
                    u.get(u.class("survarium.debug.FontDebugControl")?, "textFields")?,
                    font_size,
                )?)) {
                    field = u.construct(u.class("TextField")?, &[])?;
                    u.set(
                        field,
                        "y",
                        u.plus(Number(15.0), Number((u.number(row)) * (20.0))),
                    )?;
                    u.put(
                        u.get(u.class("survarium.debug.FontDebugControl")?, "textFields")?,
                        font_size,
                        field,
                    )?;
                    u.send(this, "addChild", &[field])?;
                } else {
                    field = u.at(
                        u.get(u.class("survarium.debug.FontDebugControl")?, "textFields")?,
                        font_size,
                    )?;
                    u.set(
                        field,
                        "y",
                        u.plus(Number(15.0), Number((u.number(row)) * (20.0))),
                    )?;
                }
                u.set(
                    field,
                    "text",
                    u.add(&[
                        u.send(font_size, "toString", &[])?,
                        u.text("->"),
                        u.string(u.plus(font_size, u.path(this, &["stepper", "value"])?)),
                    ]),
                )?;
                row = Number(f64::from(u.int(Number((u.number(row)) + 1.0)) as u32));
            }
        }
        Ok(Undefined)
    }

    fn reset_fields(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "stepper")?, "value", Number(0.0))?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_field", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(
            this,
            "_fieldSize",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(
            this,
            "textFields",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(u.class("survarium.debug.FontDebugControl")?, "_id", this)?;
        Ok(Undefined)
    }
}

pub mod logger {
    use super::*;
    pub const LOGGER: Panel = Panel {
        name: "survarium.debug.Logger",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("_field", Kind::Reference),
            Field("_id", Kind::Reference),
            Field("_stage", Kind::Reference),
            Field("textFields", Kind::Reference),
            Method("log", log),
            Method("registerStage", register_stage),
        ],
        instance: &[
            Method("configUI", config_ui),
            Method("updateFields", update_fields),
            Method("resetFields", reset_fields),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn log(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let message = u.coerce(Value::arg(args, 1), Kind::String);

        if !(u.truth(u.get(this, "_stage")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.at(u.get(this, "_field")?, target)?)) {
            u.put(u.get(this, "_field")?, target, u.text(""))?;
        } else {
            {
                let target_obj = u.get(this, "_field")?;
                let key_at = target;
                u.put(
                    target_obj,
                    key_at,
                    u.plus(u.at(target_obj, key_at)?, u.plus(u.text("\x0a"), message)),
                )?
            };
        }
        if !(u.truth(u.get(this, "_stage")?)) {
            return Ok(Undefined);
        }
        let bounds = u.send(target, "getRect", &[u.get(this, "_stage")?])?;
        u.send(u.path(this, &["_id", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["_id", "graphics"])?,
            "lineStyle",
            &[Number(2.0), Number(16777215.0), Number(1.0)],
        )?;
        u.send(
            u.path(this, &["_id", "graphics"])?,
            "drawRect",
            &[
                u.get(bounds, "x")?,
                u.get(bounds, "y")?,
                u.get(bounds, "width")?,
                u.get(bounds, "height")?,
            ],
        )?;
        if u.truth(u.get(this, "_id")?) {
            u.send(u.get(this, "_id")?, "updateFields", &[])?;
        }
        Ok(Undefined)
    }

    fn register_stage(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage_sprite = Value::arg(args, 0);
        u.set(this, "_stage", stage_sprite)?;
        Ok(Undefined)
    }

    fn config_ui(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn update_fields(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut target: Value;
        let mut bounds: Value;
        let mut field: Value;
        if !(u.truth(u.get(u.class("survarium.debug.Logger")?, "_stage")?)) {
            return Ok(Undefined);
        }
        {
            let iteration_values = u.get(u.class("survarium.debug.Logger")?, "_field")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                target = key_of;
                bounds = u.send(
                    target,
                    "getRect",
                    &[u.get(u.class("survarium.debug.Logger")?, "_stage")?],
                )?;
                if !(u.truth(u.at(
                    u.get(u.class("survarium.debug.Logger")?, "textFields")?,
                    target,
                )?)) {
                    field = u.construct(u.class("TextField")?, &[])?;
                    u.put(
                        u.get(u.class("survarium.debug.Logger")?, "textFields")?,
                        target,
                        field,
                    )?;
                    u.send(this, "addChild", &[field])?;
                } else {
                    field = u.at(
                        u.get(u.class("survarium.debug.Logger")?, "textFields")?,
                        target,
                    )?;
                }
                u.set(
                    field,
                    "text",
                    u.at(u.get(u.class("survarium.debug.Logger")?, "_field")?, target)?,
                )?;
                u.set(
                    field,
                    "y",
                    Number((u.number(u.get(bounds, "y")?)) - (u.number(u.get(bounds, "height")?))),
                )?;
            }
        }
        Ok(Undefined)
    }

    fn reset_fields(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_field", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(
            this,
            "textFields",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(u.class("survarium.debug.Logger")?, "_id", this)?;
        Ok(Undefined)
    }
}
