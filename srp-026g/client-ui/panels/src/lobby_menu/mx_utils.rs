use super::*;

pub mod name_util {
    use super::*;
    pub const NAME_UTIL: Panel = Panel {
        name: "mx.utils.NameUtil",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("VERSION", Kind::String),
            Field("counter", Kind::Int),
            Method("createUniqueName", create_unique_name),
            Method("displayObjectToString", display_object_to_string),
            Method("getUnqualifiedClassName", get_unqualified_class_name),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn create_unique_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let object = Value::arg(args, 0);

        if !(u.truth(object)) {
            return Ok(Null);
        }
        let mut name = u.coerce(u.builtin(Builtin::ClassName, &[object])?, Kind::String);
        let index = Number(f64::from(u.int(u.send(
            name,
            "indexOf",
            &[u.text("::")],
        )?)));
        if !u.equals(index, Number(-1.0)) {
            name = u.coerce(
                u.send(name, "substr", &[u.plus(index, Number(2.0))])?,
                Kind::String,
            );
        }
        let char_code = Number(f64::from(u.int(u.send(
            name,
            "charCodeAt",
            &[Number((u.number(u.get(name, "length")?)) - (1.0))],
        )?)));
        if (u.compare(char_code, Number(48.0), Comparison::GreaterEqual))
            && (u.compare(char_code, Number(57.0), Comparison::LessEqual))
        {
            name = u.coerce(u.plus(name, u.text("_")), Kind::String);
        }
        Ok(u.coerce(
            u.plus(name, {
                let prior = u.get(this, "counter")?;
                u.set(this, "counter", Number((u.number(prior)) + 1.0))?;
                prior
            }),
            Kind::String,
        ))
    }

    fn display_object_to_string(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let display_object = Value::arg(args, 0);
        let mut result = Null;
        let mut o = Null;
        let mut s = Null;
        let mut indices = Null;
        match (|| -> Reply<Option<Value>> {
            o = display_object;

            while !o.missing() {
                u.iteration()?;
                if ((u.truth(u.get(o, "parent")?)) && (u.truth(u.get(o, "stage")?)))
                    && (u.equals(u.get(o, "parent")?, u.get(o, "stage")?))
                {
                    break;
                }
                s = u.coerce(
                    if (u.has(u.text("id"), o)) && (u.truth(u.at(o, u.text("id"))?)) {
                        u.at(o, u.text("id"))?
                    } else {
                        u.get(o, "name")?
                    },
                    Kind::String,
                );
                if u.is(o, u.class("mx.core.IRepeaterClient")?) {
                    indices = u.get(
                        u.cast(o, u.class("mx.core.IRepeaterClient")?),
                        "instanceIndices",
                    )?;
                    if u.truth(indices) {
                        s = u.coerce(
                            u.plus(
                                s,
                                u.add(&[
                                    u.text("["),
                                    u.send(indices, "join", &[u.text("][")])?,
                                    u.text("]"),
                                ]),
                            ),
                            Kind::String,
                        );
                    }
                }
                result = u.coerce(
                    if result.missing() {
                        s
                    } else {
                        u.add(&[s, u.text("."), result])
                    },
                    Kind::String,
                );
                o = u.get(o, "parent")?;
            }
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(u.coerce(result, Kind::String))
    }

    fn get_unqualified_class_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let object = Value::arg(args, 0);
        let mut name: Value;

        if u.is(object, u.class("String")?) {
            name = u.coerce(u.cast(object, u.class("String")?), Kind::String);
        } else {
            name = u.coerce(u.builtin(Builtin::ClassName, &[object])?, Kind::String);
        }
        let index = Number(f64::from(u.int(u.send(
            name,
            "indexOf",
            &[u.text("::")],
        )?)));
        if !u.equals(index, Number(-1.0)) {
            name = u.coerce(
                u.send(name, "substr", &[u.plus(index, Number(2.0))])?,
                Kind::String,
            );
        }
        Ok(u.coerce(name, Kind::String))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "VERSION", u.text("4.6.0.23201"))?;
        Ok(Undefined)
    }
}
