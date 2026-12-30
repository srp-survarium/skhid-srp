use super::*;

pub mod ease {
    use super::*;
    pub const EASE: Panel = Panel {
        name: "com.greensock.easing.Ease",
        base: "Object",
        interfaces: &[],
        shared: &[Field("_baseParams", Kind::Reference)],
        instance: &[
            Field("_func", Kind::Reference),
            Field("_params", Kind::Reference),
            Field("_p1", Kind::Number),
            Field("_p2", Kind::Number),
            Field("_p3", Kind::Number),
            Field("_type", Kind::Int),
            Field("_power", Kind::Int),
            Field("_calcEnd", Kind::Boolean),
            Method("getRatio", get_ratio),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_ratio(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let p = Number(u.number(Value::arg(args, 0)));

        if !u.get(this, "_func")?.missing() {
            u.put(u.get(this, "_params")?, Number(0.0), p)?;
            return Ok(Number(u.number(u.send(
                u.get(this, "_func")?,
                "apply",
                &[Null, u.get(this, "_params")?],
            )?)));
        }
        let mut r = Number(u.number(if u.equals(u.get(this, "_type")?, Number(1.0)) {
            Number((1.0) - (u.number(p)))
        } else {
            if u.equals(u.get(this, "_type")?, Number(2.0)) {
                p
            } else {
                if u.compare(p, Number(0.5), Comparison::Less) {
                    Number((u.number(p)) * (2.0))
                } else {
                    Number(((1.0) - (u.number(p))) * (2.0))
                }
            }
        }));
        if u.equals(u.get(this, "_power")?, Number(1.0)) {
            r = Number((u.number(r)) * (u.number(r)));
        } else if u.equals(u.get(this, "_power")?, Number(2.0)) {
            r = Number((u.number(r)) * ((u.number(r)) * (u.number(r))));
        } else if u.equals(u.get(this, "_power")?, Number(3.0)) {
            r = Number((u.number(r)) * (((u.number(r)) * (u.number(r))) * (u.number(r))));
        } else if u.equals(u.get(this, "_power")?, Number(4.0)) {
            r = Number(
                (u.number(r)) * ((((u.number(r)) * (u.number(r))) * (u.number(r))) * (u.number(r))),
            );
        }
        Ok(Number(u.number(
            if u.equals(u.get(this, "_type")?, Number(1.0)) {
                Number((1.0) - (u.number(r)))
            } else {
                if u.equals(u.get(this, "_type")?, Number(2.0)) {
                    r
                } else {
                    if u.compare(p, Number(0.5), Comparison::Less) {
                        Number((u.number(r)) / (2.0))
                    } else {
                        Number((1.0) - ((u.number(r)) / (2.0)))
                    }
                }
            },
        )))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_baseParams",
            u.list(&[Number(0.0), Number(0.0), Number(1.0), Number(1.0)]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let func = args.first().copied().unwrap_or(Null);
        let extra_params = args.get(1).copied().unwrap_or(Null);
        let type_ = Number(u.number(args.get(2).copied().unwrap_or(Number(0.0))));
        let power = Number(u.number(args.get(3).copied().unwrap_or(Number(0.0))));
        u.base_init(this, "Object", &[])?;
        u.set(this, "_func", func)?;
        u.set(
            this,
            "_params",
            if u.truth(extra_params) {
                u.send(
                    u.get(u.class("com.greensock.easing.Ease")?, "_baseParams")?,
                    "concat",
                    &[extra_params],
                )?
            } else {
                u.get(u.class("com.greensock.easing.Ease")?, "_baseParams")?
            },
        )?;
        u.set(this, "_type", type_)?;
        u.set(this, "_power", power)?;
        Ok(Undefined)
    }
}
