use super::*;

pub mod strong {
    use super::*;
    pub const STRONG: Panel = Panel {
        name: "fl.transitions.easing.Strong",
        base: "Object",
        interfaces: &[],
        shared: &[
            Method("easeIn", ease_in),
            Method("easeOut", ease_out),
            Method("easeInOut", ease_in_out),
        ],
        instance: &[],
        start: None,
        create: None,
    };

    fn ease_in(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut time = Number(u.number(Value::arg(args, 0)));
        let begin = Number(u.number(Value::arg(args, 1)));
        let change = Number(u.number(Value::arg(args, 2)));
        let duration = Number(u.number(Value::arg(args, 3)));
        Ok(Number(u.number(u.plus(
            Number(
                (((((u.number(change))
                    * (u.number({
                        time = Number((u.number(time)) / (u.number(duration)));
                        time
                    })))
                    * (u.number(time)))
                    * (u.number(time)))
                    * (u.number(time)))
                    * (u.number(time)),
            ),
            begin,
        ))))
    }

    fn ease_out(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut time = Number(u.number(Value::arg(args, 0)));
        let begin = Number(u.number(Value::arg(args, 1)));
        let change = Number(u.number(Value::arg(args, 2)));
        let duration = Number(u.number(Value::arg(args, 3)));
        Ok(Number(u.number(u.plus(
            Number(
                (u.number(change))
                    * (u.number(u.plus(
                        Number(
                            ((((u.number({
                                time = Number(((u.number(time)) / (u.number(duration))) - (1.0));
                                time
                            })) * (u.number(time)))
                                * (u.number(time)))
                                * (u.number(time)))
                                * (u.number(time)),
                        ),
                        Number(1.0),
                    ))),
            ),
            begin,
        ))))
    }

    fn ease_in_out(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut time = Number(u.number(Value::arg(args, 0)));
        let begin = Number(u.number(Value::arg(args, 1)));
        let change = Number(u.number(Value::arg(args, 2)));
        let duration = Number(u.number(Value::arg(args, 3)));
        if u.compare(
            {
                time = Number((u.number(time)) / ((u.number(duration)) / (2.0)));
                time
            },
            Number(1.0),
            Comparison::Less,
        ) {
            return Ok(Number(u.number(u.plus(
                Number(
                    ((((((u.number(change)) / (2.0)) * (u.number(time))) * (u.number(time)))
                        * (u.number(time)))
                        * (u.number(time)))
                        * (u.number(time)),
                ),
                begin,
            ))));
        }
        Ok(Number(u.number(u.plus(
            Number(
                ((u.number(change)) / (2.0))
                    * (u.number(u.plus(
                        Number(
                            ((((u.number({
                                time = Number((u.number(time)) - (2.0));
                                time
                            })) * (u.number(time)))
                                * (u.number(time)))
                                * (u.number(time)))
                                * (u.number(time)),
                        ),
                        Number(2.0),
                    ))),
            ),
            begin,
        ))))
    }
}
