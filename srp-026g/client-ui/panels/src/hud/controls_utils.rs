use super::*;

pub mod padding {
    use super::*;
    pub const PADDING: Panel = Panel {
        name: "scaleform.clik.utils.Padding",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("top", Kind::Number),
            Field("bottom", Kind::Number),
            Field("left", Kind::Number),
            Field("right", Kind::Number),
            Read("vertical", get_vertical),
            Read("horizontal", get_horizontal),
            Method("toString", to_string),
        ],
        start: None,
        create: Some(build),
    };

    fn get_vertical(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            u.plus(u.get(this, "top")?, u.get(this, "bottom")?),
        )))
    }

    fn get_horizontal(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            u.plus(u.get(this, "left")?, u.get(this, "right")?),
        )))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[Padding top="),
                u.get(this, "top")?,
                u.text(" bottom="),
                u.get(this, "bottom")?,
                u.text(" left="),
                u.get(this, "left")?,
                u.text(" right="),
                u.get(this, "right")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let args_ = u.list(args.get(0..).unwrap_or_default());
        u.set(this, "top", Number(0.0))?;
        u.set(this, "bottom", Number(0.0))?;
        u.set(this, "left", Number(0.0))?;
        u.set(this, "right", Number(0.0))?;
        u.base_init(this, "Object", &[])?;
        'choice1: {
            let case_value = u.get(args_, "length")?;
            let choice = if case_value == Number(0.0) {
                0
            } else if case_value == Number(1.0) {
                1
            } else if case_value == Number(2.0) {
                2
            } else if case_value == Number(4.0) {
                3
            } else {
                4
            };
            if choice == 0 {
                break 'choice1;
            }
            if choice <= 1 {
                u.set(
                    this,
                    "top",
                    u.set(
                        this,
                        "right",
                        u.set(
                            this,
                            "bottom",
                            u.set(this, "left", Number(u.number(u.at(args_, Number(0.0))?)))?,
                        )?,
                    )?,
                )?;
                break 'choice1;
            }
            if choice <= 2 {
                u.set(
                    this,
                    "top",
                    u.set(this, "bottom", Number(u.number(u.at(args_, Number(0.0))?)))?,
                )?;
                u.set(
                    this,
                    "right",
                    u.set(this, "left", Number(u.number(u.at(args_, Number(1.0))?)))?,
                )?;
                break 'choice1;
            }
            if choice <= 3 {
                u.set(this, "top", Number(u.number(u.at(args_, Number(0.0))?)))?;
                u.set(this, "right", Number(u.number(u.at(args_, Number(1.0))?)))?;
                u.set(this, "bottom", Number(u.number(u.at(args_, Number(2.0))?)))?;
                u.set(this, "left", Number(u.number(u.at(args_, Number(3.0))?)))?;
                break 'choice1;
            }
            if choice <= 4 {
                return Err(Fault::Rejected);
            }
        }
        Ok(Undefined)
    }
}
