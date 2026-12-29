use super::*;

pub mod d_list_item_renderer {
    use super::*;
    pub const D_LIST_ITEM_RENDERER: Panel = Panel {
        name: "survarium.debug.DListItemRenderer",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("ROW_TEXT", Kind::Int),
            Field("ROW_PROGRESS", Kind::Int),
        ],
        instance: &[
            Field("_progress", Kind::Reference),
            Field("_back", Kind::Reference),
            Field("_txback", Kind::Reference),
            Field("textField", Kind::Reference),
            Field("bgColor", Kind::Uint),
            Field("pgColor", Kind::Uint),
            Field("txAlign", Kind::Uint),
            Field("txt", Kind::String),
            Field("txtColor", Kind::Uint),
            Field("state", Kind::Int),
            Field("myWidth", Kind::Int),
            Field("_data", Kind::Reference),
            Field("onConfig", Kind::Boolean),
            Read("data", get_data),
            Write("data", set_data),
            Method("setData", set_data_2),
            Method("initProp", init_prop),
            Method("configUI", config_ui),
            Method("updateValues", update_values),
            Method("updateText", update_text),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !(u.truth(value)) {
            return Ok(Undefined);
        }
        if u.equals(u.get(this, "_data")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_data", value)?;
        Ok(Undefined)
    }

    fn set_data_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_data = Value::arg(args, 0);
        u.set(this, "data", new_data)?;
        u.send(this, "updateValues", &[])?;
        Ok(Undefined)
    }

    fn init_prop(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_width = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(
            u.get(this, "textField")?,
            "width",
            Number((u.number(new_width)) - (2.0)),
        )?;
        u.set(u.get(this, "_back")?, "width", new_width)?;
        u.set(u.get(this, "_txback")?, "width", new_width)?;
        u.set(this, "myWidth", new_width)?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "onConfig", Flag(true))?;
        Ok(Undefined)
    }

    fn update_values(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let format: Value;
        let mut colors_changed: Value;
        let mut tint: Value;
        if u.truth(u.get(this, "_data")?) {
            if u.path(this, &["_data", "cur"])?.missing() {
                if !u.equals(
                    u.get(this, "txAlign")?,
                    u.path(this, &["_data", "textAlign"])?,
                ) {
                    _ = u.send(u.get(this, "textField")?, "getTextFormat", &[])?;
                    u.set(this, "txAlign", u.path(this, &["_data", "textAlign"])?)?;
                    format = u.send(u.get(this, "textField")?, "getTextFormat", &[])?;
                    u.set(format, "align", u.text("center"))?;
                    if u.equals(u.path(this, &["_data", "textAlign"])?, Number(0.0)) {
                        u.set(format, "align", u.text("left"))?;
                    } else if u.equals(u.path(this, &["_data", "textAlign"])?, Number(1.0)) {
                        u.set(format, "align", u.text("center"))?;
                    } else {
                        u.set(format, "align", u.text("right"))?;
                    }
                    u.send(u.get(this, "textField")?, "setTextFormat", &[format])?;
                    u.set(u.get(this, "textField")?, "defaultTextFormat", format)?;
                }
                if !u.equals(
                    u.path(this, &["_txback", "alpha"])?,
                    u.path(this, &["_data", "backgroundAlpha"])?,
                ) {
                    u.set(
                        u.get(this, "_txback")?,
                        "alpha",
                        u.path(this, &["_data", "backgroundAlpha"])?,
                    )?;
                }
                if !u.equals(
                    u.get(this, "txtColor")?,
                    u.path(this, &["_data", "txColor"])?,
                ) {
                    u.set(
                        u.get(this, "textField")?,
                        "textColor",
                        u.path(this, &["_data", "txColor"])?,
                    )?;
                    u.set(this, "txtColor", u.path(this, &["_data", "txColor"])?)?;
                }
                if !u.equals(u.get(this, "txt")?, u.path(this, &["_data", "text"])?) {
                    u.set(
                        u.get(this, "textField")?,
                        "text",
                        u.path(this, &["_data", "text"])?,
                    )?;
                    u.set(this, "txt", u.path(this, &["_data", "text"])?)?;
                }
                if !u.equals(
                    u.get(this, "state")?,
                    u.get(u.class("survarium.debug.DListItemRenderer")?, "ROW_TEXT")?,
                ) {
                    u.set(u.get(this, "_progress")?, "visible", Flag(false))?;
                    u.set(u.get(this, "_back")?, "visible", Flag(false))?;
                    u.set(u.get(this, "_txback")?, "visible", Flag(true))?;
                    u.set(
                        this,
                        "state",
                        u.get(u.class("survarium.debug.DListItemRenderer")?, "ROW_TEXT")?,
                    )?;
                }
            } else {
                if !u.equals(
                    u.get(this, "state")?,
                    u.get(
                        u.class("survarium.debug.DListItemRenderer")?,
                        "ROW_PROGRESS",
                    )?,
                ) {
                    u.set(u.get(this, "_progress")?, "visible", Flag(true))?;
                    u.set(u.get(this, "_back")?, "visible", Flag(true))?;
                    u.set(u.get(this, "_txback")?, "visible", Flag(false))?;
                    u.set(
                        this,
                        "state",
                        u.get(
                            u.class("survarium.debug.DListItemRenderer")?,
                            "ROW_PROGRESS",
                        )?,
                    )?;
                }
                if u.path(this, &["_data", "tot"])?.missing() {
                    u.set(u.get(this, "_data")?, "tot", Number(1.0))?;
                }
                if !u.equals(
                    u.path(this, &["_progress", "alpha"])?,
                    u.path(this, &["_data", "progressAlpha"])?,
                ) {
                    u.set(
                        u.get(this, "_progress")?,
                        "alpha",
                        u.path(this, &["_data", "progressAlpha"])?,
                    )?;
                }
                if !u.equals(
                    u.path(this, &["_back", "alpha"])?,
                    u.path(this, &["_data", "backgroundAlpha"])?,
                ) {
                    u.set(
                        u.get(this, "_back")?,
                        "alpha",
                        u.path(this, &["_data", "backgroundAlpha"])?,
                    )?;
                }
                colors_changed = Flag(false);
                if (!u.equals(
                    u.get(this, "pgColor")?,
                    u.path(this, &["_data", "pgColor"])?,
                )) || (!u.equals(
                    u.get(this, "bgColor")?,
                    u.path(this, &["_data", "bgColor"])?,
                )) {
                    colors_changed = Flag(true);
                    u.set(this, "pgColor", u.path(this, &["_data", "pgColor"])?)?;
                    u.set(this, "bgColor", u.path(this, &["_data", "bgColor"])?)?;
                }
                if !u.equals(u.get(this, "txAlign")?, Number(1.0)) {
                    u.set(this, "txAlign", Number(1.0))?;
                    format = u.send(u.get(this, "textField")?, "getTextFormat", &[])?;
                    u.set(format, "align", u.text("center"))?;
                    u.set(u.get(this, "textField")?, "defaultTextFormat", format)?;
                }
                if !u.equals(
                    u.get(this, "txtColor")?,
                    u.path(this, &["_data", "txColor"])?,
                ) {
                    u.set(
                        u.get(this, "textField")?,
                        "textColor",
                        u.path(this, &["_data", "txColor"])?,
                    )?;
                    u.set(this, "txtColor", u.path(this, &["_data", "txColor"])?)?;
                }
                if !u.equals(u.get(this, "txt")?, u.path(this, &["_data", "text"])?) {
                    u.set(
                        u.get(this, "textField")?,
                        "text",
                        u.path(this, &["_data", "text"])?,
                    )?;
                    u.set(this, "txt", u.path(this, &["_data", "text"])?)?;
                }
                u.set(
                    u.get(this, "_progress")?,
                    "width",
                    Number(
                        (u.number(u.get(this, "myWidth")?))
                            * ((u.number(u.path(this, &["_data", "cur"])?))
                                / (u.number(u.path(this, &["_data", "tot"])?))),
                    ),
                )?;
                if u.truth(colors_changed) {
                    tint = u.path(this, &["_progress", "body", "transform", "colorTransform"])?;
                    u.set(tint, "color", u.get(this, "pgColor")?)?;
                    u.set(
                        u.path(this, &["_progress", "body", "transform"])?,
                        "colorTransform",
                        tint,
                    )?;
                    tint = u.path(this, &["_back", "body", "transform", "colorTransform"])?;
                    u.set(tint, "color", u.get(this, "bgColor")?)?;
                    u.set(
                        u.path(this, &["_back", "body", "transform"])?,
                        "colorTransform",
                        tint,
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        u.send(this, "updateValues", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ROW_TEXT", Number(1.0))?;
        u.set(this, "ROW_PROGRESS", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "state", Number(-1.0))?;
        u.set(this, "myWidth", Number(128.0))?;
        u.base_init(this, "Sprite", &[])?;
        let format = u.send(u.get(this, "textField")?, "getTextFormat", &[])?;
        u.set(format, "font", u.text("tahoma"))?;
        Ok(Undefined)
    }
}

pub mod row {
    use super::*;
    pub const ROW: Panel = Panel {
        name: "survarium.debug.Row",
        base: "MovieClip",
        interfaces: &[],
        shared: &[Field("my_columns", Kind::Int), Field("length", Kind::Uint)],
        instance: &[
            Field("rowHeight", Kind::Int),
            Field("elements", Kind::Reference),
            Field("_my_width", Kind::Int),
            Write("my_width", set_my_width),
            Read("my_width", get_my_width),
            Write("length", set_length),
            Write("columns", set_columns),
            Method("updateElemetns", update_elemetns),
            Method("updateElemetnsW", update_elemetns_w),
            Method("addElement", add_element),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_my_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "_my_width", value)?;
        u.send(this, "updateElemetnsW", &[])?;
        Ok(Undefined)
    }

    fn get_my_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_my_width")?))))
    }

    fn set_length(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut item: Value;
        u.set(u.class("survarium.debug.Row")?, "length", value)?;
        let mut i = Number(0.0);

        while u.compare(i, value, Comparison::Less) {
            u.iteration()?;
            if u.compare(
                u.path(this, &["elements", "length"])?,
                i,
                Comparison::LessEqual,
            ) {
                item = u.construct(u.class("DebugItem1")?, &[])?;
                u.send(item, "initProp", &[u.get(this, "my_width")?])?;
                u.send(u.get(this, "elements")?, "push", &[item])?;
                u.set(
                    item,
                    "y",
                    Number((u.number(i)) * (u.number(u.get(this, "rowHeight")?))),
                )?;
            } else {
                item = u.at(u.get(this, "elements")?, i)?;
            }
            if !(u.truth(u.send(this, "contains", &[item])?)) {
                u.send(this, "addChild", &[item])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }

        while u.compare(i, u.path(this, &["elements", "length"])?, Comparison::Less) {
            u.iteration()?;
            item = u.at(u.get(this, "elements")?, i)?;
            u.send(this, "removeChild", &[item])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn set_columns(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut item: Value;
        let mut i = Number(0.0);

        while u.compare(i, value, Comparison::Less) {
            u.iteration()?;
            item = u.construct(u.class("DebugItem1")?, &[])?;
            u.send(item, "initProp", &[u.get(this, "my_width")?])?;
            u.send(this, "addChild", &[item])?;
            u.send(u.get(this, "elements")?, "push", &[item])?;
            u.set(
                item,
                "y",
                Number((u.number(i)) * (u.number(u.get(this, "rowHeight")?))),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn update_elemetns(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item: Value;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["elements", "length"])?, Comparison::Less) {
            u.iteration()?;
            item = u.at(u.get(this, "elements")?, i)?;
            u.set(
                item,
                "y",
                Number((u.number(i)) * (u.number(u.get(this, "rowHeight")?))),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn update_elemetns_w(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut item: Value;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["elements", "length"])?, Comparison::Less) {
            u.iteration()?;
            item = u.at(u.get(this, "elements")?, i)?;
            u.send(item, "initProp", &[u.get(this, "my_width")?])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn add_element(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let element = Value::arg(args, 0);
        u.send(this, "addChild", &[element])?;
        u.send(u.get(this, "elements")?, "push", &[element])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "my_columns", Number(1.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "rowHeight", Number(20.0))?;
        u.set(this, "elements", u.construct(u.class("Vector")?, &[])?)?;
        u.set(this, "_my_width", Number(128.0))?;
        u.base_init(this, "MovieClip", &[])?;
        Ok(Undefined)
    }
}
