use super::*;

pub mod back {
    use super::*;
    pub const BACK: Panel = Panel {
        name: "com.greensock.easing.Back",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("easeOut", Kind::Reference),
            Field("easeIn", Kind::Reference),
            Field("easeInOut", Kind::Reference),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "easeOut",
            u.construct(u.class("com.greensock.easing.BackOut")?, &[])?,
        )?;
        u.set(
            this,
            "easeIn",
            u.construct(u.class("com.greensock.easing.BackIn")?, &[])?,
        )?;
        u.set(
            this,
            "easeInOut",
            u.construct(u.class("com.greensock.easing.BackInOut")?, &[])?,
        )?;
        Ok(Undefined)
    }
}

pub mod back_in {
    use super::*;
    pub const BACK_IN: Panel = Panel {
        name: "com.greensock.easing.BackIn",
        base: "com.greensock.easing.Ease",
        interfaces: &[],
        shared: &[Field("ease", Kind::Reference)],
        instance: &[Method("getRatio", get_ratio), Method("config", config)],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_ratio(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let progress = Number(u.number(Value::arg(args, 0)));
        Ok(Number(
            ((u.number(progress)) * (u.number(progress)))
                * (((u.number(u.plus(u.get(this, "_p1")?, Number(1.0)))) * (u.number(progress)))
                    - (u.number(u.get(this, "_p1")?))),
        ))
    }

    fn config(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let overshoot = Number(u.number(args.first().copied().unwrap_or(Number(1.70158))));
        u.construct(u.class("com.greensock.easing.BackIn")?, &[overshoot])
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "ease",
            u.construct(u.class("com.greensock.easing.BackIn")?, &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let overshoot = Number(u.number(args.first().copied().unwrap_or(Number(1.70158))));
        u.base_init(this, "com.greensock.easing.Ease", &[])?;
        u.set(this, "_p1", overshoot)?;
        Ok(Undefined)
    }
}

pub mod back_in_out {
    use super::*;
    pub const BACK_IN_OUT: Panel = Panel {
        name: "com.greensock.easing.BackInOut",
        base: "com.greensock.easing.Ease",
        interfaces: &[],
        shared: &[Field("ease", Kind::Reference)],
        instance: &[Method("getRatio", get_ratio), Method("config", config)],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_ratio(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut progress = Number(u.number(Value::arg(args, 0)));
        Ok(Number(u.number(
            if u.compare(
                {
                    progress = Number((u.number(progress)) * (2.0));
                    progress
                },
                Number(1.0),
                Comparison::Less,
            ) {
                Number(
                    (((0.5) * (u.number(progress))) * (u.number(progress)))
                        * (((u.number(u.plus(u.get(this, "_p2")?, Number(1.0))))
                            * (u.number(progress)))
                            - (u.number(u.get(this, "_p2")?))),
                )
            } else {
                Number(
                    (0.5)
                        * (u.number(u.plus(
                            Number(
                                ((u.number({
                                    progress = Number((u.number(progress)) - (2.0));
                                    progress
                                })) * (u.number(progress)))
                                    * (u.number(u.plus(
                                        Number(
                                            (u.number(u.plus(u.get(this, "_p2")?, Number(1.0))))
                                                * (u.number(progress)),
                                        ),
                                        u.get(this, "_p2")?,
                                    ))),
                            ),
                            Number(2.0),
                        ))),
                )
            },
        )))
    }

    fn config(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let overshoot = Number(u.number(args.first().copied().unwrap_or(Number(1.70158))));
        u.construct(u.class("com.greensock.easing.BackInOut")?, &[overshoot])
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "ease",
            u.construct(u.class("com.greensock.easing.BackInOut")?, &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let overshoot = Number(u.number(args.first().copied().unwrap_or(Number(1.70158))));
        u.base_init(this, "com.greensock.easing.Ease", &[])?;
        u.set(this, "_p1", overshoot)?;
        u.set(
            this,
            "_p2",
            Number((u.number(u.get(this, "_p1")?)) * (1.525)),
        )?;
        Ok(Undefined)
    }
}

pub mod back_out {
    use super::*;
    pub const BACK_OUT: Panel = Panel {
        name: "com.greensock.easing.BackOut",
        base: "com.greensock.easing.Ease",
        interfaces: &[],
        shared: &[Field("ease", Kind::Reference)],
        instance: &[Method("getRatio", get_ratio), Method("config", config)],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_ratio(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut progress = Number(u.number(Value::arg(args, 0)));
        Ok(Number(u.number(u.plus(
            Number(
                ((u.number({
                    progress = Number((u.number(progress)) - (1.0));
                    progress
                })) * (u.number(progress)))
                    * (u.number(u.plus(
                        Number(
                            (u.number(u.plus(u.get(this, "_p1")?, Number(1.0))))
                                * (u.number(progress)),
                        ),
                        u.get(this, "_p1")?,
                    ))),
            ),
            Number(1.0),
        ))))
    }

    fn config(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let overshoot = Number(u.number(args.first().copied().unwrap_or(Number(1.70158))));
        u.construct(u.class("com.greensock.easing.BackOut")?, &[overshoot])
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "ease",
            u.construct(u.class("com.greensock.easing.BackOut")?, &[])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let overshoot = Number(u.number(args.first().copied().unwrap_or(Number(1.70158))));
        u.base_init(this, "com.greensock.easing.Ease", &[])?;
        u.set(this, "_p1", overshoot)?;
        Ok(Undefined)
    }
}
