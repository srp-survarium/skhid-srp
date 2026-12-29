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
        Ok(Number(f64::from(
            u.int(u.path(this, &["content", "height"])?),
        )))
    }

    fn set_offset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Value::arg(args, 0);
        let y = Value::arg(args, 1);
        u.set(this, "_ofsetX", x)?;
        u.set(this, "_ofsetY", y)?;
        let columns = u.get(this, "columns")?;
        let headers = u.get(this, "columnsNames")?;
        let mut left = u.number(u.get(this, "_sx")?);
        let top = u.number(u.get(this, "_sy")?);
        let inset = u.number(u.get(this, "_name_ofsetX")?);
        let height = u.plus(u.get(this, "rowH")?, y);
        for i in 0..u.int(u.get(columns, "length")?) {
            u.iteration()?;
            let index = Number(f64::from(i));
            let column = u.at(columns, index)?;
            let header = u.at(headers, index)?;
            u.set(column, "y", Number(top + 25.))?;
            u.set(column, "x", Number(left))?;
            u.set(column, "rowHeight", height)?;
            u.send(column, "updateElemetns", &[])?;
            u.set(header, "y", Number(top + 5.))?;
            u.set(header, "x", Number(left + inset))?;
            left += u.number(u.get(column, "my_width")?) + u.number(x);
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

    fn new_header(u: &dyn Ui) -> Reply {
        let header = u.construct(u.class("TextField")?, &[])?;
        u.set(header, "textColor", Number(0xffffffu32.into()))?;
        u.set(header, "selectable", Flag(false))?;
        let shadow = u.construct(
            u.class("DropShadowFilter")?,
            &[
                Number(0.),
                Number(45.),
                Number(0.),
                Number(1.),
                Number(4.),
                Number(4.),
                Number(1.5),
            ],
        )?;
        u.set(header, "filters", u.list(&[shadow]))?;
        Ok(header)
    }

    fn set_props(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let props = u.elements(Value::arg(args, 0))?;
        let count = props.len();
        let columns = u.get(this, "columns")?;
        let headers = u.get(this, "columnsNames")?;
        let content = u.get(this, "content")?;
        let previous = u.elements(columns)?.len();
        let offset = u.get(this, "_ofsetY")?;
        let row_height = u.plus(u.get(this, "rowH")?, offset);
        let inset = u.number(u.get(this, "_name_ofsetX")?);
        for (i, prop) in props.into_iter().enumerate() {
            u.iteration()?;
            let index = Number(i as f64);
            let width = u.get(prop, "width")?;
            let (column, header) = if i < previous {
                (u.at(columns, index)?, u.at(headers, index)?)
            } else {
                let column = u.construct(u.class("Rower")?, &[])?;
                u.set(column, "mouseChildren", Flag(false))?;
                u.set(column, "mouseEnabled", Flag(false))?;
                let header = new_header(u)?;
                u.send(columns, "push", &[column])?;
                u.send(headers, "push", &[header])?;
                u.send(content, "addChild", &[column])?;
                u.send(content, "addChild", &[header])?;
                (column, header)
            };
            u.set(column, "rowHeight", row_height)?;
            u.set(column, "my_width", width)?;
            if i >= previous {
                u.set(
                    column,
                    "length",
                    u.get(u.class("survarium.debug.Row")?, "length")?,
                )?;
            }

            let align = match u.int(u.get(prop, "textAlign")?) {
                0 => "left",
                1 => "center",
                _ => "right",
            };
            let format = u.construct(u.class("TextFormat")?, &[])?;
            u.set(format, "font", u.text("tahoma"))?;
            u.set(format, "align", u.text(align))?;
            let label = u.get(prop, "name")?;
            let label = if u.truth(label) {
                label
            } else {
                u.at(u.get(this, "names")?, index)?
            };
            u.set(header, "text", label)?;
            u.set(header, "width", Number(u.number(width) - inset))?;
            u.send(header, "setTextFormat", &[format])?;
        }
        for _ in count..previous {
            u.iteration()?;
            for list in [columns, headers] {
                let child = u.send(list, "pop", &[])?;
                u.send(content, "removeChild", &[child])?;
            }
        }
        u.send(this, "setOffset", &[u.get(this, "_ofsetX")?, offset])?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let columns = u.elements(u.get(this, "columns")?)?;
        // Parse the nested game data before changing any live row. A
        // malformed refresh must leave the previous table intact.
        let rows = u
            .elements(Value::arg(args, 0))?
            .into_iter()
            .map(|row| {
                let cells = u.elements(row)?;
                if cells.len() > columns.len() {
                    return Err(Fault::Argument);
                }
                Ok(cells)
            })
            .collect::<Reply<Vec<_>>>()?;
        let height = Number(rows.len() as f64);
        for (x, column) in columns.into_iter().enumerate() {
            u.iteration()?;
            u.set(column, "length", height)?;
            let cells = u.elements(u.get(column, "elements")?)?;
            for (cell, row) in cells.into_iter().zip(&rows) {
                if let Some(data) = row.get(x) {
                    u.iteration()?;
                    u.send(cell, "setData", &[*data])?;
                }
            }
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
        // The initial debug table has two placeholder rows. Rebinding
        // headers later must not append another placeholder to each column.
        u.set(u.class("survarium.debug.Row")?, "length", Number(2.))?;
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
