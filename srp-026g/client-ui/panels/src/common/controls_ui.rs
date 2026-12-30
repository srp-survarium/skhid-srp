use super::*;

pub mod input_details {
    use super::*;
    pub const INPUT_DETAILS: Panel = Panel {
        name: "scaleform.clik.ui.InputDetails",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("type", Kind::String),
            Field("code", Kind::Number),
            Field("value", Kind::Any),
            Field("navEquivalent", Kind::String),
            Field("controllerIndex", Kind::Uint),
            Field("ctrlKey", Kind::Boolean),
            Field("altKey", Kind::Boolean),
            Field("shiftKey", Kind::Boolean),
            Method("toString", to_string),
        ],
        start: None,
        create: Some(build),
    };

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[InputDetails code="),
                u.get(this, "code")?,
                u.text(", type="),
                u.get(this, "type")?,
                u.text(" value="),
                u.get(this, "value")?,
                u.text(", navEquivalent="),
                u.get(this, "navEquivalent")?,
                u.text(", controllerIndex="),
                u.get(this, "controllerIndex")?,
                u.text(", ctrlKey="),
                u.get(this, "ctrlKey")?,
                u.text(", altKey="),
                u.get(this, "altKey")?,
                u.text(", shiftKey="),
                u.get(this, "shiftKey")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let code = Number(u.number(Value::arg(args, 1)));
        let value = Value::arg(args, 2);
        let nav_equivalent = u.coerce(args.get(3).copied().unwrap_or(Null), Kind::String);
        let controller_index = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let ctrl_key = Flag(u.truth(args.get(5).copied().unwrap_or(Flag(false))));
        let alt_key = Flag(u.truth(args.get(6).copied().unwrap_or(Flag(false))));
        let shift_key = Flag(u.truth(args.get(7).copied().unwrap_or(Flag(false))));
        u.base_init(this, "Object", &[])?;
        u.set(this, "type", type_)?;
        u.set(this, "code", code)?;
        u.set(this, "value", value)?;
        u.set(this, "navEquivalent", nav_equivalent)?;
        u.set(this, "controllerIndex", controller_index)?;
        u.set(this, "ctrlKey", ctrl_key)?;
        u.set(this, "altKey", alt_key)?;
        u.set(this, "shiftKey", shift_key)?;
        Ok(Undefined)
    }
}
