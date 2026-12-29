use super::*;

pub mod tween {
    use super::*;
    pub const TWEEN: Panel = Panel {
        name: "scaleform.clik.motion.Tween",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ticker", Kind::Reference),
            Field("workingMatrix", Kind::Reference),
            Field("firstTween", Kind::Reference),
            Field("lastTime", Kind::Uint),
            Field("degToRad", Kind::Number),
            Field("propsDO", Kind::Reference),
            Method("tick", tick),
            Method("removeTween", remove_tween),
            Method("removeAllTweens", remove_all_tweens),
        ],
        instance: &[
            Field("target", Kind::Reference),
            Field("duration", Kind::Number),
            Field("ease", Kind::Reference),
            Field("easeParam", Kind::Reference),
            Field("onComplete", Kind::Reference),
            Field("onChange", Kind::Reference),
            Field("data", Kind::Reference),
            Field("nextTween", Kind::Reference),
            Field("frameBased", Kind::Boolean),
            Field("delay", Kind::Number),
            Field("loop", Kind::Boolean),
            Field("fastTransform", Kind::Boolean),
            Field("invalid", Kind::Boolean),
            Field("next", Kind::Reference),
            Field("prev", Kind::Reference),
            Field("_position", Kind::Number),
            Field("_paused", Kind::Boolean),
            Field("startMatrix", Kind::Reference),
            Field("deltaMatrix", Kind::Reference),
            Field("transform", Kind::Reference),
            Field("targetDO", Kind::Reference),
            Field("firstProp", Kind::Reference),
            Field("props", Kind::Reference),
            Write("position", set_position),
            Read("position", get_position),
            Read("paused", get_paused),
            Write("paused", set_paused),
            Method("reset", reset),
            Method("quickSet", quick_set),
            Method("constructProp", construct_prop),
            Method("init", init),
            Method("updatePosition", update_position),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn tick(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let t = Number(u.number(u.builtin(Builtin::Time, &[])?));
        let delta = Number((u.number(t)) - (u.number(u.get(this, "lastTime")?)));
        u.set(this, "lastTime", t)?;
        let mut tween = u.get(this, "firstTween")?;

        while u.truth(tween) {
            u.iteration()?;
            u.send(
                tween,
                "updatePosition",
                &[if u.truth(u.get(tween, "frameBased")?) {
                    Number(1.0)
                } else {
                    delta
                }],
            )?;
            tween = u.get(tween, "next")?;
        }
        Ok(Undefined)
    }

    fn remove_tween(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tween = Value::arg(args, 0);
        if u.truth(u.get(tween, "prev")?) {
            u.set(u.get(tween, "prev")?, "next", u.get(tween, "next")?)?;
        }
        if u.truth(u.get(tween, "next")?) {
            u.set(u.get(tween, "next")?, "prev", u.get(tween, "prev")?)?;
        }
        if u.equals(tween, u.get(this, "firstTween")?) {
            u.set(this, "firstTween", u.get(tween, "next")?)?;
        }
        u.set(tween, "prev", u.set(tween, "next", Null)?)?;
        Ok(Undefined)
    }

    fn remove_all_tweens(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "firstTween", Null)?;
        Ok(Undefined)
    }

    fn set_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(
            this,
            "updatePosition",
            &[Number(
                (u.number(u.plus(value, u.get(this, "delay")?)))
                    - (u.number(u.get(this, "_position")?)),
            )],
        )?;
        Ok(Undefined)
    }

    fn get_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.get(this, "_position")?)) - (u.number(u.get(this, "delay")?)),
        ))
    }

    fn get_paused(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_paused")?)))
    }

    fn set_paused(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_paused")?) {
            return Ok(Undefined);
        }
        u.set(this, "_paused", value)?;
        if u.truth(value) {
            u.send(
                u.class("scaleform.clik.motion.Tween")?,
                "removeTween",
                &[this],
            )?;
        } else {
            if u.truth(u.get(u.class("scaleform.clik.motion.Tween")?, "firstTween")?) {
                u.set(
                    u.get(u.class("scaleform.clik.motion.Tween")?, "firstTween")?,
                    "prev",
                    this,
                )?;
                u.set(
                    this,
                    "next",
                    u.get(u.class("scaleform.clik.motion.Tween")?, "firstTween")?,
                )?;
            }
            u.set(u.class("scaleform.clik.motion.Tween")?, "firstTween", this)?;
            if u.compare(
                u.get(this, "_position")?,
                u.plus(u.get(this, "delay")?, u.get(this, "duration")?),
                Comparison::GreaterEqual,
            ) {
                u.set(this, "_position", Number(0.0))?;
            }
        }
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_position", Number(0.0))?;
        Ok(Undefined)
    }

    fn quick_set(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let props = Value::arg(args, 0);
        let mut name: Value;
        {
            let iteration_values = props;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(key_of, Kind::String);
                u.put(this, name, u.at(props, name)?)?;
            }
        }
        Ok(Undefined)
    }

    fn construct_prop(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);

        let prop = u.construct(u.class("Prop")?, &[])?;
        u.set(prop, "name", name)?;
        u.set(prop, "prev", Null)?;
        if u.truth(u.get(this, "firstProp")?) {
            u.set(u.get(this, "firstProp")?, "prev", prop)?;
        }
        u.set(prop, "next", u.get(this, "firstProp")?)?;
        u.set(this, "firstProp", prop)
    }

    fn init(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut name: Value;
        let mut prop: Value;
        u.set(this, "firstProp", Null)?;
        let mut use_matrix = Flag(false);
        {
            let iteration_values = u.get(this, "props")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(key_of, Kind::String);
                if ((u.truth(u.get(this, "fastTransform")?))
                    && (u.truth(u.get(this, "transform")?)))
                    && (u.truth(u.at(
                        u.get(u.class("scaleform.clik.motion.Tween")?, "propsDO")?,
                        name,
                    )?))
                {
                    use_matrix = Flag(true);
                } else {
                    prop = u.send(this, "constructProp", &[name])?;
                    u.set(
                        prop,
                        "delta",
                        Number(
                            (u.number(u.at(u.get(this, "props")?, name)?))
                                - (u.number(u.set(
                                    prop,
                                    "start",
                                    u.at(u.get(this, "target")?, name)?,
                                )?)),
                        ),
                    )?;
                }
            }
        }
        if u.truth(use_matrix) {
            u.set(
                this,
                "startMatrix",
                u.construct(
                    u.class("Matrix")?,
                    &[
                        u.path(this, &["targetDO", "scaleX"])?,
                        Number(
                            (u.number(u.path(this, &["targetDO", "rotation"])?))
                                * (u.number(
                                    u.get(u.class("scaleform.clik.motion.Tween")?, "degToRad")?,
                                )),
                        ),
                        u.path(this, &["targetDO", "alpha"])?,
                        u.path(this, &["targetDO", "scaleY"])?,
                        u.path(this, &["targetDO", "x"])?,
                        u.path(this, &["targetDO", "y"])?,
                    ],
                )?,
            )?;
            u.set(
                this,
                "deltaMatrix",
                u.construct(
                    u.class("Matrix")?,
                    &[
                        if u.truth(
                            u.builtin(Builtin::IsNan, &[u.path(this, &["props", "scaleX"])?])?,
                        ) {
                            Number(0.0)
                        } else {
                            Number(
                                (u.number(u.path(this, &["props", "scaleX"])?))
                                    - (u.number(u.path(this, &["startMatrix", "a"])?)),
                            )
                        },
                        if u.truth(
                            u.builtin(Builtin::IsNan, &[u.path(this, &["props", "rotation"])?])?,
                        ) {
                            Number(0.0)
                        } else {
                            Number(
                                ((u.number(u.path(this, &["props", "rotation"])?))
                                    - (u.number(u.path(this, &["targetDO", "rotation"])?)))
                                    * (u.number(u.get(
                                        u.class("scaleform.clik.motion.Tween")?,
                                        "degToRad",
                                    )?)),
                            )
                        },
                        if u.truth(
                            u.builtin(Builtin::IsNan, &[u.path(this, &["props", "alpha"])?])?,
                        ) {
                            Number(0.0)
                        } else {
                            Number(
                                (u.number(u.path(this, &["props", "alpha"])?))
                                    - (u.number(u.path(this, &["startMatrix", "c"])?)),
                            )
                        },
                        if u.truth(
                            u.builtin(Builtin::IsNan, &[u.path(this, &["props", "scaleY"])?])?,
                        ) {
                            Number(0.0)
                        } else {
                            Number(
                                (u.number(u.path(this, &["props", "scaleY"])?))
                                    - (u.number(u.path(this, &["startMatrix", "d"])?)),
                            )
                        },
                        if u.truth(u.builtin(Builtin::IsNan, &[u.path(this, &["props", "x"])?])?) {
                            Number(0.0)
                        } else {
                            Number(
                                (u.number(u.path(this, &["props", "x"])?))
                                    - (u.number(u.path(this, &["startMatrix", "tx"])?)),
                            )
                        },
                        if u.truth(u.builtin(Builtin::IsNan, &[u.path(this, &["props", "y"])?])?) {
                            Number(0.0)
                        } else {
                            Number(
                                (u.number(u.path(this, &["props", "y"])?))
                                    - (u.number(u.path(this, &["startMatrix", "ty"])?)),
                            )
                        },
                    ],
                )?,
            )?;
        }
        u.set(this, "props", Null)?;
        Ok(Undefined)
    }

    fn update_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let r: Value;
        let c: Value;
        let s: Value;
        if u.get(this, "target")?.missing() {
            u.set(this, "paused", Flag(true))?;

            return Ok(Undefined);
        }
        u.set(this, "_position", u.plus(u.get(this, "_position")?, value))?;
        if u.compare(
            u.get(this, "_position")?,
            u.get(this, "delay")?,
            Comparison::LessEqual,
        ) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "props")?) {
            u.send(this, "init", &[])?;
        }
        let mut ratio = Number(
            ((u.number(u.get(this, "_position")?)) - (u.number(u.get(this, "delay")?)))
                / (u.number(u.get(this, "duration")?)),
        );
        let complete = Flag(u.compare(ratio, Number(1.0), Comparison::GreaterEqual));
        if u.truth(complete) {
            ratio = Number(1.0);
            u.set(
                this,
                "_position",
                u.plus(u.get(this, "duration")?, u.get(this, "delay")?),
            )?;
        }
        if !u.get(this, "ease")?.missing() {
            ratio = Number(u.number(if u.get(this, "easeParam")?.missing() {
                u.send(
                    this,
                    "ease",
                    &[ratio, Number(0.0), Number(1.0), Number(1.0)],
                )?
            } else {
                u.send(
                    this,
                    "ease",
                    &[
                        ratio,
                        Number(0.0),
                        Number(1.0),
                        Number(1.0),
                        u.get(this, "easeParam")?,
                    ],
                )?
            }));
        }
        if u.truth(u.get(this, "startMatrix")?) {
            r = Number(u.number(u.plus(
                u.path(this, &["startMatrix", "b"])?,
                Number((u.number(u.path(this, &["deltaMatrix", "b"])?)) * (u.number(ratio))),
            )));
            if u.truth(r) {
                c = Number(u.number(u.send(u.class("Math")?, "cos", &[r])?));
                s = Number(u.number(u.send(u.class("Math")?, "sin", &[r])?));
            } else {
                c = Number(1.0);
                s = Number(0.0);
            }
            u.set(
                u.get(u.class("scaleform.clik.motion.Tween")?, "workingMatrix")?,
                "a",
                u.plus(
                    Number((u.number(c)) * (u.number(u.path(this, &["startMatrix", "a"])?))),
                    Number((u.number(u.path(this, &["deltaMatrix", "a"])?)) * (u.number(ratio))),
                ),
            )?;
            u.set(
                u.get(u.class("scaleform.clik.motion.Tween")?, "workingMatrix")?,
                "b",
                s,
            )?;
            u.set(
                u.get(u.class("scaleform.clik.motion.Tween")?, "workingMatrix")?,
                "c",
                Number(-(u.number(s))),
            )?;
            u.set(
                u.get(u.class("scaleform.clik.motion.Tween")?, "workingMatrix")?,
                "d",
                u.plus(
                    Number((u.number(c)) * (u.number(u.path(this, &["startMatrix", "d"])?))),
                    Number((u.number(u.path(this, &["deltaMatrix", "d"])?)) * (u.number(ratio))),
                ),
            )?;
            u.set(
                u.get(u.class("scaleform.clik.motion.Tween")?, "workingMatrix")?,
                "tx",
                u.plus(
                    u.path(this, &["startMatrix", "tx"])?,
                    Number((u.number(u.path(this, &["deltaMatrix", "tx"])?)) * (u.number(ratio))),
                ),
            )?;
            u.set(
                u.get(u.class("scaleform.clik.motion.Tween")?, "workingMatrix")?,
                "ty",
                u.plus(
                    u.path(this, &["startMatrix", "ty"])?,
                    Number((u.number(u.path(this, &["deltaMatrix", "ty"])?)) * (u.number(ratio))),
                ),
            )?;
            u.set(
                u.get(this, "transform")?,
                "matrix",
                u.get(u.class("scaleform.clik.motion.Tween")?, "workingMatrix")?,
            )?;
            if u.truth(u.path(this, &["deltaMatrix", "c"])?) {
                u.set(
                    u.get(this, "targetDO")?,
                    "alpha",
                    u.plus(
                        u.path(this, &["startMatrix", "c"])?,
                        Number(
                            (u.number(u.path(this, &["deltaMatrix", "c"])?)) * (u.number(ratio)),
                        ),
                    ),
                )?;
            }
        }
        let mut prop = u.get(this, "firstProp")?;

        while u.truth(prop) {
            u.iteration()?;
            u.put(
                u.get(this, "target")?,
                u.get(prop, "name")?,
                u.plus(
                    u.get(prop, "start")?,
                    Number((u.number(u.get(prop, "delta")?)) * (u.number(ratio))),
                ),
            )?;
            prop = u.get(prop, "next")?;
        }
        if !u.get(this, "onChange")?.missing() {
            u.send(this, "onChange", &[this])?;
        }
        if u.truth(complete) {
            if u.truth(u.get(this, "loop")?) {
                u.send(this, "reset", &[])?;
            } else {
                u.set(this, "paused", Flag(true))?;
            }
            if u.truth(u.get(this, "nextTween")?) {
                u.set(u.get(this, "nextTween")?, "paused", Flag(false))?;
            }
            if !u.get(this, "onComplete")?.missing() {
                u.send(this, "onComplete", &[this])?;
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ticker", u.construct(u.class("Shape")?, &[])?)?;
        u.set(this, "workingMatrix", u.construct(u.class("Matrix")?, &[])?)?;
        u.set(this, "lastTime", u.builtin(Builtin::Time, &[])?)?;
        u.set(
            this,
            "degToRad",
            Number(((1.0) / (180.0)) * (u.number(u.get(u.class("Math")?, "PI")?))),
        )?;
        u.set(
            this,
            "propsDO",
            u.record(&[
                ("x", Flag(true)),
                ("y", Flag(true)),
                ("rotation", Flag(true)),
                ("scaleX", Flag(true)),
                ("scaleY", Flag(true)),
                ("alpha", Flag(true)),
            ]),
        )?;
        u.send(
            u.get(this, "ticker")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(u.class("scaleform.clik.motion.Tween")?, "tick")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let duration_value = Number(u.number(Value::arg(args, 0)));
        let target_value = args.get(1).copied().unwrap_or(Null);
        let props_value = args.get(2).copied().unwrap_or(Null);
        let quick_set = args.get(3).copied().unwrap_or(Null);
        u.set(this, "delay", Number(0.0))?;
        u.set(this, "fastTransform", Flag(true))?;
        u.set(this, "_position", Number(0.0))?;
        u.set(this, "_paused", Flag(true))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "duration", duration_value)?;
        u.set(this, "target", target_value)?;
        if u.is(target_value, u.class("DisplayObject")?) {
            u.set(
                this,
                "targetDO",
                u.cast(target_value, u.class("DisplayObject")?),
            )?;
            u.set(this, "transform", u.path(this, &["targetDO", "transform"])?)?;
        }
        u.set(this, "props", props_value)?;
        if u.truth(quick_set) {
            u.send(this, "quickSet", &[quick_set])?;
        }
        if (quick_set.missing()) || (u.get(quick_set, "paused")?.missing()) {
            u.set(this, "paused", Flag(false))?;
        }
        Ok(Undefined)
    }
}
