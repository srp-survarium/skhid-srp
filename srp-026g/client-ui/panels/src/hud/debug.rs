use super::*;

pub mod damage {
    use super::*;
    pub const DAMAGE: Panel = Panel {
        name: "survarium.debug.Damage",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("layoutData", Kind::Reference),
            Field("_prop1", Kind::Reference),
            Field("_prop2", Kind::Reference),
            Field("_prop3", Kind::Reference),
            Field("_prop4", Kind::Reference),
            Field("_prop5", Kind::Reference),
            Field("_prop6", Kind::Reference),
            Field("_prop7", Kind::Reference),
            Field("_prop8", Kind::Reference),
            Field("_prop9", Kind::Reference),
            Field("_prop10", Kind::Reference),
            Field("_prop11", Kind::Reference),
            Field("_prop12", Kind::Reference),
            Field("_prop13", Kind::Reference),
            Field("_prop14", Kind::Reference),
            Field("_prop15", Kind::Reference),
            Field("_prop16", Kind::Reference),
            Field("_prop17", Kind::Reference),
            Field("_prop18", Kind::Reference),
            Field("_prop19", Kind::Reference),
            Field("_prop20", Kind::Reference),
            Field("newName", Kind::Reference),
            Method("set", set),
            Method("setNames", set_names),
            Method("fillNames", fill_names),
            Method("getColor", get_color),
            Method("sortItems", sort_items),
        ],
        start: None,
        create: Some(build),
    };

    fn set(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let part = Number(f64::from(u.int(Value::arg(args, 0))));
        let val = Number(u.number(Value::arg(args, 1)));
        let val_m = Number(u.number(Value::arg(args, 2)));
        let affect = u.coerce(Value::arg(args, 3), Kind::String);

        let v_pos = Number(f64::from(u.int(part)));
        let v_trg = u.at(
            this,
            u.plus(
                u.text("_prop"),
                u.send(
                    Number(f64::from(u.int(u.plus(v_pos, Number(1.0))))),
                    "toString",
                    &[],
                )?,
            ),
        )?;
        if !(u.truth(v_trg)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(v_trg, "visible")?)) {
            u.set(v_trg, "visible", Flag(true))?;
        }
        let v_str = u.coerce(
            u.add(&[
                u.send(u.send(val, "toFixed", &[Number(3.0)])?, "toString", &[])?,
                u.text("/"),
                u.send(u.send(val_m, "toFixed", &[Number(3.0)])?, "toString", &[])?,
            ]),
            Kind::String,
        );
        if !u.equals(u.path(v_trg, &["textValue", "text"])?, v_str) {
            u.set(u.get(v_trg, "textValue")?, "text", v_str)?;
        }
        let dmg = Number(f64::from(
            u.int(Number(((u.number(val)) / (u.number(val_m))) * (510.0))),
        ));
        let v_color = Number(f64::from(u.int(u.send(
            this,
            "getColor",
            &[
                u.send(
                    u.class("Math")?,
                    "min",
                    &[Number((510.0) - (u.number(dmg))), Number(255.0)],
                )?,
                u.send(u.class("Math")?, "min", &[dmg, Number(255.0)])?,
                Number(0.0),
            ],
        )?) as u32));
        if !u.equals(u.path(v_trg, &["textName", "textColor"])?, v_color) {
            u.set(u.get(v_trg, "textName")?, "textColor", v_color)?;
        }
        let text_status = u.get(v_trg, "textStatus")?;
        if u.truth(affect) {
            if !u.equals(u.get(text_status, "textColor")?, v_color) {
                u.set(text_status, "textColor", v_color)?;
            }
            if !u.equals(u.get(text_status, "text")?, affect) {
                u.set(text_status, "text", affect)?;
            }
        } else if !u.equals(u.get(text_status, "text")?, u.text("")) {
            u.set(text_status, "text", u.text(""))?;
        }
        Ok(Undefined)
    }

    fn set_names(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        u.set(this, "newName", u.list(&[]))?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(value, "length")?, Comparison::Less) {
            u.iteration()?;
            u.put(
                u.get(this, "newName")?,
                u.get(u.at(value, i)?, "index")?,
                u.get(u.at(value, i)?, "name")?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "sortItems", &[])?;
        u.send(this, "fillNames", &[])?;
        Ok(Undefined)
    }

    fn fill_names(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["newName", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.truth(u.at(
                this,
                u.plus(
                    u.text("_prop"),
                    u.send(u.plus(i, Number(1.0)), "toString", &[])?,
                ),
            )?) {
                u.set(
                    u.at(
                        u.at(
                            this,
                            u.plus(
                                u.text("_prop"),
                                u.send(u.plus(i, Number(1.0)), "toString", &[])?,
                            ),
                        )?,
                        u.text("textName"),
                    )?,
                    "text",
                    u.at(u.get(this, "newName")?, i)?,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn get_color(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let r = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let g = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let b = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        let color = Number(f64::from(u.int(Number(f64::from(
            u.int(Number(f64::from(
                u.int(Number(f64::from((u.int(r)).wrapping_shl(16_i32 as u32))))
                    | u.int(Number(f64::from((u.int(g)).wrapping_shl(8_i32 as u32)))),
            ))) | u.int(b),
        ))) as u32));
        Ok(Number(f64::from(u.int(color) as u32)))
    }

    fn sort_items(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let step_x = Number(f64::from(u.int(Number(220.0)) as u32));
        let step_y = Number(f64::from(u.int(Number(42.0)) as u32));
        let max_l = Number(f64::from(u.int(Number((u.number(step_x)) * (5.0))) as u32));
        let mut pos_x = Number(0.0);
        let mut pos_y = Number(0.0);
        let mut i = Number(0.0);
        while u.compare(i, Number(20.0), Comparison::Less) {
            u.iteration()?;
            renderer = u.at(
                this,
                u.plus(
                    u.text("_prop"),
                    u.send(u.plus(i, Number(1.0)), "toString", &[])?,
                ),
            )?;
            if u.truth(renderer) {
                u.set(renderer, "x", pos_x)?;
                u.set(renderer, "y", pos_y)?;
                pos_x = Number(f64::from(u.int(u.plus(pos_x, step_x)) as u32));
                if u.equals(pos_x, max_l) {
                    pos_y = Number(f64::from(u.int(u.plus(pos_y, step_y)) as u32));
                    pos_x = Number(0.0);
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "newName",
            u.list(&[
                u.text("test1"),
                u.text("test2"),
                u.text("test3"),
                u.text("test4"),
                u.text("test5"),
                u.text("test6"),
                u.text("test7"),
                u.text("test8"),
                u.text("test9"),
                u.text("test10"),
                u.text("test11"),
                u.text("test12"),
                u.text("test13"),
                u.text("test14"),
                u.text("test15"),
                u.text("test16"),
                u.text("test17"),
                u.text("test18"),
                u.text("test19"),
                u.text("test20"),
            ]),
        )?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "fillNames", &[])?;
        let mut i = Number(0.0);
        while u.compare(i, Number(20.0), Comparison::Less) {
            u.iteration()?;
            if u.truth(u.at(
                this,
                u.plus(
                    u.text("_prop"),
                    u.send(u.plus(i, Number(1.0)), "toString", &[])?,
                ),
            )?) {
                u.set(
                    u.at(
                        this,
                        u.plus(
                            u.text("_prop"),
                            u.send(u.plus(i, Number(1.0)), "toString", &[])?,
                        ),
                    )?,
                    "visible",
                    Flag(false),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }
}

pub const DAMAGE_RENDER: Panel = Panel {
    name: "survarium.debug.DamageRender",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[
        Field("textName", Kind::Reference),
        Field("textValue", Kind::Reference),
        Field("textStatus", Kind::Reference),
    ],
    start: None,
    create: None,
};
