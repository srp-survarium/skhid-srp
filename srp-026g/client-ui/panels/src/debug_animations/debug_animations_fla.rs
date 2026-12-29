use super::*;

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "debug_animations_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("names", Kind::Reference),
            Field("dataP", Kind::Reference),
            Field("_ofsetX", Kind::Number),
            Field("_ofsetY", Kind::Number),
            Field("_name_ofsetX", Kind::Number),
            Field("rowH", Kind::Int),
            Field("_sx", Kind::Int),
            Field("_sy", Kind::Int),
            Field("columns", Kind::Reference),
            Field("columnsNames", Kind::Reference),
            Field("columnsn", Kind::Uint),
            Field("content", Kind::Reference),
            Write("vertival_offset", set_vertival_offset),
            Write("horizontal_offset", set_horizontal_offset),
            Method("getHeight", get_height),
            Method("setOffset", set_offset),
            Method("setShift", set_shift),
            Method("setProps", set_props),
            Method("setData", set_data),
            Method("onStageResize", on_stage_resize),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_vertival_offset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_ofsetX", value)?;
        u.send(
            this,
            "setOffset",
            &[u.get(this, "_ofsetX")?, u.get(this, "_ofsetY")?],
        )?;
        Ok(Undefined)
    }

    fn set_horizontal_offset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_ofsetY", value)?;
        u.send(
            this,
            "setOffset",
            &[u.get(this, "_ofsetX")?, u.get(this, "_ofsetY")?],
        )?;
        Ok(Undefined)
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(f64::from(
            u.int(u.path(this, &["content", "height"])?),
        ))))))
    }

    fn set_offset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let offset_x = Value::arg(args, 0);
        let offset_y = Value::arg(args, 1);

        let mut column: Value;
        let mut header: Value;
        let mut column_x = u.get(this, "_sx")?;
        u.set(this, "_ofsetX", offset_x)?;
        u.set(this, "_ofsetY", offset_y)?;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["columns", "length"])?, Comparison::Less) {
            u.iteration()?;
            column = u.at(u.get(this, "columns")?, i)?;
            header = u.at(u.get(this, "columnsNames")?, i)?;
            u.set(column, "y", u.plus(u.get(this, "_sy")?, Number(25.0)))?;
            u.set(column, "x", column_x)?;
            u.set(
                column,
                "rowHeight",
                u.plus(u.get(this, "rowH")?, u.get(this, "_ofsetY")?),
            )?;
            u.send(column, "updateElemetns", &[])?;
            u.set(header, "y", u.plus(u.get(this, "_sy")?, Number(5.0)))?;
            u.set(header, "x", u.plus(column_x, u.get(this, "_name_ofsetX")?))?;
            if u.truth(u.get(column, "width")?) {
                column_x = u.plus(
                    column_x,
                    u.plus(u.get(column, "my_width")?, u.get(this, "_ofsetX")?),
                );
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn set_shift(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shift_x = Number(f64::from(u.int(Value::arg(args, 0))));
        let shift_y = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))),
        ));
        u.set(this, "_sx", shift_x)?;
        u.set(this, "_sy", shift_y)?;
        u.send(
            this,
            "setOffset",
            &[u.get(this, "_ofsetX")?, u.get(this, "_ofsetY")?],
        )?;
        Ok(Undefined)
    }

    fn set_props(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let props = Value::arg(args, 0);

        let mut format: Value;
        let mut column: Value;
        let mut header: Value;
        let mut column_x = u.get(this, "_sx")?;
        let mut i = Number(0.0);

        while u.compare(i, u.get(props, "length")?, Comparison::Less) {
            u.iteration()?;
            if (u.equals(i, u.path(this, &["columns", "length"])?))
                || (!(u.truth(u.at(u.get(this, "columns")?, i)?)))
            {
                column = u.construct(u.class("Rower")?, &[])?;
                u.set(column, "mouseChildren", Flag(false))?;
                u.set(column, "mouseEnabled", Flag(false))?;
                u.send(u.get(this, "columns")?, "push", &[column])?;
            } else {
                column = u.at(u.get(this, "columns")?, i)?;
            }
            u.set(
                column,
                "rowHeight",
                u.plus(u.get(this, "rowH")?, u.get(this, "_ofsetY")?),
            )?;
            u.set(column, "my_width", u.get(u.at(props, i)?, "width")?)?;
            u.set(column, "columns", Number(1.0))?;
            format = u.construct(u.class("TextFormat")?, &[])?;
            u.set(format, "font", u.text("tahoma"))?;
            if u.get(u.at(props, i)?, "textAlign")?.missing() {
                u.set(u.at(props, i)?, "textAlign", Number(0.0))?;
            }
            if u.equals(u.get(u.at(props, i)?, "textAlign")?, Number(0.0)) {
                u.set(format, "align", u.text("left"))?;
            } else if u.equals(u.get(u.at(props, i)?, "textAlign")?, Number(1.0)) {
                u.set(format, "align", u.text("center"))?;
            } else {
                u.set(format, "align", u.text("right"))?;
            }
            if !(u.truth(u.at(u.get(this, "columnsNames")?, i)?)) {
                header = u.construct(u.class("TextField")?, &[])?;
                u.set(header, "textColor", Number(16777215.0))?;
                u.put(u.get(this, "columnsNames")?, i, header)?;
                u.set(header, "selectable", Flag(false))?;
                u.set(
                    header,
                    "filters",
                    u.list(&[u.construct(
                        u.class("DropShadowFilter")?,
                        &[
                            Number(0.0),
                            Number(45.0),
                            Number(0.0),
                            Number(1.0),
                            Number(4.0),
                            Number(4.0),
                            Number(1.5),
                        ],
                    )?]),
                )?;
            } else {
                header = u.at(u.get(this, "columnsNames")?, i)?;
            }
            if u.truth(u.get(u.at(props, i)?, "name")?) {
                u.set(header, "text", u.get(u.at(props, i)?, "name")?)?;
            } else {
                u.set(header, "text", u.at(u.get(this, "names")?, i)?)?;
            }
            u.set(
                header,
                "width",
                Number(
                    (u.number(u.get(u.at(props, i)?, "width")?))
                        - (u.number(u.get(this, "_name_ofsetX")?)),
                ),
            )?;
            u.send(header, "setTextFormat", &[format])?;
            column_x = u.plus(
                column_x,
                u.plus(u.get(u.at(props, i)?, "width")?, u.get(this, "_ofsetX")?),
            );
            u.send(u.get(this, "content")?, "addChild", &[column])?;
            u.send(u.get(this, "content")?, "addChild", &[header])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }

        while u.compare(i, u.path(this, &["columns", "length"])?, Comparison::Less) {
            u.iteration()?;
            column = u.at(u.get(this, "columns")?, i)?;
            header = u.at(u.get(this, "columnsNames")?, i)?;
            u.send(u.get(this, "content")?, "removeChild", &[column])?;
            u.send(u.get(this, "content")?, "removeChild", &[header])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            this,
            "setOffset",
            &[u.get(this, "_ofsetX")?, u.get(this, "_ofsetY")?],
        )?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        let mut row: Value;
        let mut j: Value;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["columns", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(u.get(this, "columns")?, i)?,
                "length",
                u.get(rows, "length")?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);

        while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            row = u.at(rows, i)?;
            j = Number(0.0);

            while u.compare(j, u.get(row, "length")?, Comparison::Less) {
                u.iteration()?;
                u.send(
                    u.at(u.get(u.at(u.get(this, "columns")?, j)?, "elements")?, i)?,
                    "setData",
                    &[u.at(u.at(rows, i)?, j)?],
                )?;
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn on_stage_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "content")?, "x", Number(0.0))?;
        u.set(u.get(this, "content")?, "y", Number(0.0))?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "names",
            u.list(&[
                u.text("Object name"),
                u.text("Synchronization group\x09"),
                u.text("Additivity layer"),
                u.text("Bones mask"),
                u.text("Animation name"),
                u.text("Weight"),
                u.text("Time"),
                u.text("scale"),
                u.text("Time"),
                u.text("Interval id"),
                u.text("Interval time"),
            ]),
        )?;
        u.set(
            u.get(this, "stage")?,
            "scaleMode",
            u.get(u.class("StageScaleMode")?, "NO_SCALE")?,
        )?;
        u.set(
            this,
            "dataP",
            u.list(&[
                u.record(&[("width", Number(80.0)), ("textAlign", Number(1.0))]),
                u.record(&[("width", Number(100.0))]),
                u.record(&[("width", Number(50.0))]),
                u.record(&[("width", Number(20.0))]),
                u.record(&[("width", Number(20.0))]),
                u.record(&[("width", Number(100.0))]),
                u.record(&[("width", Number(100.0))]),
                u.record(&[("width", Number(40.0))]),
                u.record(&[("width", Number(25.0))]),
                u.record(&[("width", Number(80.0))]),
            ]),
        )?;
        u.set(this, "_ofsetX", Number(2.0))?;
        u.set(this, "_ofsetY", Number(2.0))?;
        u.set(this, "_name_ofsetX", Number(2.0))?;
        u.set(this, "rowH", Number(20.0))?;
        u.set(this, "_sx", Number(10.0))?;
        u.set(this, "_sy", Number(10.0))?;
        u.set(this, "columns", u.construct(u.class("Vector")?, &[])?)?;
        u.set(this, "columnsNames", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "columnsn", Number(5.0))?;
        u.set(this, "content", u.construct(u.class("MovieClip")?, &[])?)?;
        u.send(this, "addChild", &[u.get(this, "content")?])?;
        u.send(this, "setProps", &[u.get(this, "dataP")?])?;
        u.set(
            this,
            "dataP",
            u.list(&[
                u.record(&[("width", Number(20.0)), ("textAlign", Number(1.0))]),
                u.record(&[("width", Number(40.0))]),
                u.record(&[("width", Number(40.0))]),
                u.record(&[("width", Number(20.0))]),
                u.record(&[("width", Number(20.0))]),
                u.record(&[("width", Number(100.0))]),
                u.record(&[("width", Number(100.0))]),
                u.record(&[("width", Number(40.0))]),
                u.record(&[("width", Number(25.0))]),
                u.record(&[("width", Number(80.0))]),
            ]),
        )?;
        u.send(this, "setProps", &[u.get(this, "dataP")?])?;
        u.set(u.get(this, "stage")?, "scaleMode", u.text("noScale"))?;
        u.set(u.get(this, "stage")?, "align", u.text("TL"))?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onStageResize")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}
