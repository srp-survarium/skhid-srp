use super::*;

pub mod localization_data {
    use super::*;
    pub const LOCALIZATION_DATA: Panel = Panel {
        name: "survarium.data.LocalizationData",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_data", Kind::Reference),
            Field("_dict", Kind::Reference),
            Field("_dict_callback", Kind::Reference),
            Field("_nullLocals", Kind::Reference),
            Method("setData", set_data),
            Method("getName", get_name),
            Method("format", format),
            Method("logNullLocals", log_null_locals),
            Method("addCallback", add_callback),
            Method("addTextField", add_text_field),
            Method("addButton", add_button),
            Method("updateCallbacks", update_callbacks),
            Method("updateFileds", update_fileds),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.set(
            this,
            "_nullLocals",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.send(this, "updateFileds", &[])?;
        u.send(this, "updateCallbacks", &[])?;
        Ok(Undefined)
    }

    fn get_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if (u.truth(u.get(this, "_data")?)) && (!u.at(u.get(this, "_data")?, value)?.missing()) {
            return Ok(u.coerce(u.at(u.get(this, "_data")?, value)?, Kind::String));
        }
        u.put(u.get(this, "_nullLocals")?, value, Flag(true))?;
        Ok(u.coerce(u.plus(u.text("#"), value), Kind::String))
    }

    fn format(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let values = u.list(args.get(1..).unwrap_or_default());

        let mut text = u.coerce(u.send(this, "getName", &[value])?, Kind::String);
        let mut i = Number(0.0);
        while u.compare(i, u.get(values, "length")?, Comparison::Less) {
            u.iteration()?;
            text = u.coerce(
                u.send(
                    u.send(
                        text,
                        "split",
                        &[u.add(&[u.text("%"), u.plus(i, Number(1.0)), u.text("$s")])],
                    )?,
                    "join",
                    &[u.string(u.at(values, i)?)],
                )?,
                Kind::String,
            );
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(u.coerce(text, Kind::String))
    }

    fn log_null_locals(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut tx: Value;
        let mut str = u.text("");
        {
            let iteration_values = u.get(this, "_nullLocals")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tx = key_of;
                str = u.coerce(
                    u.plus(str, u.plus(u.string(tx), u.text("\x0a"))),
                    Kind::String,
                );
            }
        }
        Ok(Undefined)
    }

    fn add_callback(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let fn_ = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        if u.truth(u.get(this, "_data")?) {
            u.call(fn_, &[u.send(this, "getName", &[value])?])?;
        } else {
            u.put(u.get(this, "_dict_callback")?, fn_, value)?;
        }
        Ok(Undefined)
    }

    fn add_text_field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tx = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        u.put(u.get(this, "_dict")?, tx, value)?;
        if u.truth(u.get(this, "_data")?) {
            u.set(tx, "text", u.send(this, "getName", &[value])?)?;
        }
        Ok(Undefined)
    }

    fn add_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bt = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        u.put(u.get(this, "_dict")?, bt, value)?;
        if u.truth(u.get(this, "_data")?) {
            u.set(bt, "label", u.send(this, "getName", &[value])?)?;
        }
        Ok(Undefined)
    }

    fn update_callbacks(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut fn_: Value;
        let mut fnc: Value;
        {
            let iteration_values = u.get(this, "_dict_callback")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                fn_ = key_of;
                fnc = u.cast(fn_, u.class("Function")?);
                u.call(
                    fnc,
                    &[u.send(
                        this,
                        "getName",
                        &[u.at(u.get(this, "_dict_callback")?, fn_)?],
                    )?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn update_fileds(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut tx: Value;
        {
            let iteration_values = u.get(this, "_dict")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tx = key_of;
                if u.is(tx, u.class("TextField")?) {
                    u.set(
                        tx,
                        "text",
                        u.send(this, "getName", &[u.at(u.get(this, "_dict")?, tx)?])?,
                    )?;
                } else if u.is(tx, u.class("scaleform.clik.controls.Button")?) {
                    u.set(
                        tx,
                        "label",
                        u.send(this, "getName", &[u.at(u.get(this, "_dict")?, tx)?])?,
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_dict",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(
            this,
            "_dict_callback",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(
            this,
            "_nullLocals",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        Ok(Undefined)
    }
}

pub mod localization_data_login_menu {
    use super::*;
    pub const LOCALIZATION_DATA_LOGIN_MENU: Panel = Panel {
        name: "survarium.data.LocalizationData",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_data", Kind::Reference),
            Field("_dict", Kind::Reference),
            Field("_dict_callback", Kind::Reference),
            Field("_nullLocals", Kind::Reference),
            Method("setData", set_data),
            Method("getName", get_name),
            Method("logNullLocals", log_null_locals),
            Method("addCallback", add_callback),
            Method("addTextField", add_text_field),
            Method("addButton", add_button),
            Method("updateCallbacks", update_callbacks),
            Method("updateFileds", update_fileds),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.set(
            this,
            "_nullLocals",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.send(this, "updateFileds", &[])?;
        u.send(this, "updateCallbacks", &[])?;
        Ok(Undefined)
    }

    fn get_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if (u.truth(u.get(this, "_data")?)) && (!u.at(u.get(this, "_data")?, value)?.missing()) {
            return Ok(u.coerce(u.at(u.get(this, "_data")?, value)?, Kind::String));
        }
        u.put(u.get(this, "_nullLocals")?, value, Flag(true))?;
        Ok(u.coerce(u.plus(u.text("#"), value), Kind::String))
    }

    fn log_null_locals(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut tx: Value;
        let mut str = u.text("");
        {
            let iteration_values = u.get(this, "_nullLocals")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tx = key_of;
                str = u.coerce(
                    u.plus(str, u.plus(u.string(tx), u.text("\x0a"))),
                    Kind::String,
                );
            }
        }
        Ok(Undefined)
    }

    fn add_callback(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let fn_ = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        if u.truth(u.get(this, "_data")?) {
            u.call(fn_, &[u.send(this, "getName", &[value])?])?;
        } else {
            u.put(u.get(this, "_dict_callback")?, fn_, value)?;
        }
        Ok(Undefined)
    }

    fn add_text_field(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tx = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        u.put(u.get(this, "_dict")?, tx, value)?;
        if u.truth(u.get(this, "_data")?) {
            u.set(tx, "text", u.send(this, "getName", &[value])?)?;
        }
        Ok(Undefined)
    }

    fn add_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bt = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        u.put(u.get(this, "_dict")?, bt, value)?;
        if u.truth(u.get(this, "_data")?) {
            u.set(bt, "label", u.send(this, "getName", &[value])?)?;
        }
        Ok(Undefined)
    }

    fn update_callbacks(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut fn_: Value;
        let mut fnc: Value;
        {
            let iteration_values = u.get(this, "_dict_callback")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                fn_ = key_of;
                fnc = u.cast(fn_, u.class("Function")?);
                u.call(
                    fnc,
                    &[u.send(
                        this,
                        "getName",
                        &[u.at(u.get(this, "_dict_callback")?, fn_)?],
                    )?],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn update_fileds(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut tx: Value;
        {
            let iteration_values = u.get(this, "_dict")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tx = key_of;
                if u.is(tx, u.class("TextField")?) {
                    u.set(
                        tx,
                        "text",
                        u.send(this, "getName", &[u.at(u.get(this, "_dict")?, tx)?])?,
                    )?;
                } else if u.is(tx, u.class("scaleform.clik.controls.Button")?) {
                    u.set(
                        tx,
                        "label",
                        u.send(this, "getName", &[u.at(u.get(this, "_dict")?, tx)?])?,
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_dict",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(
            this,
            "_dict_callback",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(
            this,
            "_nullLocals",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        Ok(Undefined)
    }
}
