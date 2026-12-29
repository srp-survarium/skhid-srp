use super::*;

pub mod tween_lite {
    use super::*;
    pub const TWEEN_LITE: Panel = Panel {
        name: "com.greensock.TweenLite",
        base: "com.greensock.core.Animation",
        interfaces: &[],
        shared: &[
            Field("version", Kind::String),
            Field("defaultEase", Kind::Reference),
            Field("defaultOverwrite", Kind::String),
            Field("ticker", Kind::Reference),
            Field("_plugins", Kind::Reference),
            Field("_onPluginEvent", Kind::Reference),
            Field("_tweenLookup", Kind::Reference),
            Field("_reservedProps", Kind::Reference),
            Field("_overwriteLookup", Kind::Reference),
            Method("to", to),
            Method("from", from),
            Method("fromTo", from_to),
            Method("_prepVars", _prep_vars),
            Method("delayedCall", delayed_call),
            Method("set", set),
            Method("_dumpGarbage", _dump_garbage),
            Method("killTweensOf", kill_tweens_of),
            Method("killDelayedCallsTo", kill_delayed_calls_to),
            Method("getTweensOf", get_tweens_of),
            Method("_register", _register),
            Method("_applyOverwrite", _apply_overwrite),
            Method("_checkOverlap", _check_overlap),
        ],
        instance: &[
            Field("target", Kind::Reference),
            Field("ratio", Kind::Number),
            Field("_propLookup", Kind::Reference),
            Field("_firstPT", Kind::Reference),
            Field("_targets", Kind::Reference),
            Field("_ease", Kind::Reference),
            Field("_easeType", Kind::Int),
            Field("_easePower", Kind::Int),
            Field("_siblings", Kind::Reference),
            Field("_overwrite", Kind::Int),
            Field("_overwrittenProps", Kind::Reference),
            Field("_notifyPluginsOfEnabled", Kind::Boolean),
            Field("_startAt", Kind::Reference),
            Method("_init", _init),
            Method("_initProps", _init_props),
            Method("render", render),
            Method("_kill", _kill),
            Method("invalidate", invalidate),
            Method("_enabled", _enabled),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn to(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let duration = Number(u.number(Value::arg(args, 1)));
        let vars = Value::arg(args, 2);
        u.construct(
            u.class("com.greensock.TweenLite")?,
            &[target, duration, vars],
        )
    }

    fn from(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let duration = Number(u.number(Value::arg(args, 1)));
        let mut vars = Value::arg(args, 2);
        vars = u.send(this, "_prepVars", &[vars, Flag(true)])?;
        u.set(vars, "runBackwards", Flag(true))?;
        u.construct(
            u.class("com.greensock.TweenLite")?,
            &[target, duration, vars],
        )
    }

    fn from_to(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let duration = Number(u.number(Value::arg(args, 1)));
        let mut from_vars = Value::arg(args, 2);
        let mut to_vars = Value::arg(args, 3);
        to_vars = u.send(this, "_prepVars", &[to_vars, Flag(true)])?;
        from_vars = u.send(this, "_prepVars", &[from_vars])?;
        u.set(to_vars, "startAt", from_vars)?;
        u.set(to_vars, "immediateRender", {
            let test = Flag(!u.equals(u.get(to_vars, "immediateRender")?, Flag(false)));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(from_vars, "immediateRender")?, Flag(false)))
            }
        })?;
        u.construct(
            u.class("com.greensock.TweenLite")?,
            &[target, duration, to_vars],
        )
    }

    fn _prep_vars(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut vars = Value::arg(args, 0);
        let immediate_render = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        if u.truth(u.get(vars, "_isGSVars")?) {
            vars = u.get(vars, "vars")?;
        }
        if (u.truth(immediate_render)) && (!(u.has(u.text("immediateRender"), vars))) {
            u.set(vars, "immediateRender", Flag(true))?;
        }
        Ok(vars)
    }

    fn delayed_call(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let delay = Number(u.number(Value::arg(args, 0)));
        let callback = Value::arg(args, 1);
        let params = args.get(2).copied().unwrap_or(Null);
        let use_frames = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(false))));
        u.construct(
            u.class("com.greensock.TweenLite")?,
            &[
                callback,
                Number(0.0),
                u.record(&[
                    ("delay", delay),
                    ("onComplete", callback),
                    ("onCompleteParams", params),
                    ("onReverseComplete", callback),
                    ("onReverseCompleteParams", params),
                    ("immediateRender", Flag(false)),
                    ("useFrames", use_frames),
                    ("overwrite", Number(0.0)),
                ]),
            ],
        )
    }

    fn set(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let vars = Value::arg(args, 1);
        u.construct(
            u.class("com.greensock.TweenLite")?,
            &[target, Number(0.0), vars],
        )
    }

    fn _dump_garbage(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        let mut a: Value;
        let mut tgt: Value;
        if Number(f64::from(
            (u.int(Number(
                (u.number(u.get(u.class("com.greensock.core.Animation")?, "_rootFrame")?)) / (60.0),
            )))
            .wrapping_shr(0_i32 as u32),
        )) == Number(
            (u.number(u.get(u.class("com.greensock.core.Animation")?, "_rootFrame")?)) / (60.0),
        ) {
            {
                let iteration_values = u.get(this, "_tweenLookup")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    tgt = key_of;
                    a = u.at(u.get(this, "_tweenLookup")?, tgt)?;
                    i = Number(f64::from(u.int(u.get(a, "length")?)));

                    while u.compare(
                        {
                            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                            i
                        },
                        Number(-1.0),
                        Comparison::Greater,
                    ) {
                        u.iteration()?;
                        if u.truth(u.get(u.at(a, i)?, "_gc")?) {
                            u.send(a, "splice", &[i, Number(1.0)])?;
                        }
                    }
                    if u.get(a, "length")? == Number(0.0) {
                        u.remove(u.get(this, "_tweenLookup")?, tgt)?;
                    }
                }
            }
        }
        Ok(Undefined)
    }

    fn kill_tweens_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let mut only_active = args.get(1).copied().unwrap_or(Flag(false));
        let mut vars = args.get(2).copied().unwrap_or(Null);

        if u.type_of(only_active) == u.text("object") {
            vars = only_active;
            only_active = Flag(false);
        }
        let a = u.send(
            u.class("com.greensock.TweenLite")?,
            "getTweensOf",
            &[target, only_active],
        )?;
        let mut i = Number(f64::from(u.int(u.get(a, "length")?)));

        while u.compare(
            {
                i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                i
            },
            Number(-1.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(u.at(a, i)?, "_kill", &[vars, target])?;
        }
        Ok(Undefined)
    }

    fn kill_delayed_calls_to(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let func = Value::arg(args, 0);
        u.send(this, "killTweensOf", &[func])?;
        Ok(Undefined)
    }

    fn get_tweens_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let only_active = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let mut i: Value;
        let mut a: Value;
        let mut j: Value;
        let mut t: Value;
        if ((u.is(target, u.class("Array")?))
            && (!u.equals(u.type_of(u.at(target, Number(0.0))?), u.text("string"))))
            && (!u.equals(u.type_of(u.at(target, Number(0.0))?), u.text("number")))
        {
            i = Number(f64::from(u.int(u.get(target, "length")?)));
            a = u.list(&[]);

            while u.compare(
                {
                    i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                    i
                },
                Number(-1.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                a = u.send(
                    a,
                    "concat",
                    &[u.send(this, "getTweensOf", &[u.at(target, i)?, only_active])?],
                )?;
            }
            i = Number(f64::from(u.int(u.get(a, "length")?)));

            while u.compare(
                {
                    i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                    i
                },
                Number(-1.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                t = u.at(a, i)?;
                j = Number(f64::from(u.int(i)));

                while u.compare(
                    {
                        j = Number(f64::from(u.int(Number((u.number(j)) - 1.0))));
                        j
                    },
                    Number(-1.0),
                    Comparison::Greater,
                ) {
                    u.iteration()?;
                    if t == u.at(a, j)? {
                        u.send(a, "splice", &[i, Number(1.0)])?;
                    }
                }
            }
        } else {
            a = u.send(u.send(this, "_register", &[target])?, "concat", &[])?;
            i = Number(f64::from(u.int(u.get(a, "length")?)));

            while u.compare(
                {
                    i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                    i
                },
                Number(-1.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                if (u.truth(u.get(u.at(a, i)?, "_gc")?))
                    || ((u.truth(only_active))
                        && (!(u.truth(u.send(u.at(a, i)?, "isActive", &[])?))))
                {
                    u.send(a, "splice", &[i, Number(1.0)])?;
                }
            }
        }
        Ok(a)
    }

    fn _register(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let tween = args.get(1).copied().unwrap_or(Null);
        let scrub = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));

        let mut i: Value;
        let mut a = u.at(u.get(this, "_tweenLookup")?, target)?;
        if a.missing() {
            a = u.put(u.get(this, "_tweenLookup")?, target, u.list(&[]))?;
        }
        if u.truth(tween) {
            i = Number(f64::from(u.int(u.get(a, "length")?)));
            u.put(a, i, tween)?;
            if u.truth(scrub) {
                while u.compare(
                    {
                        i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                        i
                    },
                    Number(-1.0),
                    Comparison::Greater,
                ) {
                    u.iteration()?;
                    if u.at(a, i)? == tween {
                        u.send(a, "splice", &[i, Number(1.0)])?;
                    }
                }
            }
        }
        Ok(a)
    }

    fn _apply_overwrite(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tween_target = Value::arg(args, 0);
        let tween = Value::arg(args, 1);
        let props = Value::arg(args, 2);
        let mode = Number(f64::from(u.int(Value::arg(args, 3))));
        let siblings = Value::arg(args, 4);
        let mut i: Value;
        let mut changed = Flag(false);
        let mut sibling: Value;

        let mut global_start = Number(f64::NAN);
        let count: Value;
        if (u.equals(mode, Number(1.0))) || (u.compare(mode, Number(4.0), Comparison::GreaterEqual))
        {
            count = Number(f64::from(u.int(u.get(siblings, "length")?)));
            i = Number(0.0);

            while u.compare(i, count, Comparison::Less) {
                u.iteration()?;
                sibling = u.at(siblings, i)?;
                if !u.equals(sibling, tween) {
                    if !(u.truth(u.get(sibling, "_gc")?))
                        && u.truth(u.send(sibling, "_enabled", &[Flag(false), Flag(false)])?)
                    {
                        changed = Flag(true);
                    }
                } else if u.equals(mode, Number(5.0)) {
                    break;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            return Ok(Flag(u.truth(changed)));
        }
        let cur_time = Number(u.number(u.plus(u.get(tween, "_startTime")?, Number(1e-10))));
        let overlaps = u.list(&[]);
        let mut overlap_count = Number(0.0);
        let zero_dur = Flag(u.equals(u.get(tween, "_duration")?, Number(0.0)));
        i = Number(f64::from(u.int(u.get(siblings, "length")?)));

        while u.compare(
            {
                i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                i
            },
            Number(-1.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            sibling = u.at(siblings, i)?;
            if ((sibling == tween) || (u.truth(u.get(sibling, "_gc")?)))
                || (u.truth(u.get(sibling, "_paused")?))
            {
                continue;
            }
            if !u.equals(u.get(sibling, "_timeline")?, u.get(tween, "_timeline")?) {
                global_start = Number(u.number({
                    let test = global_start;
                    if u.truth(test) {
                        test
                    } else {
                        u.send(this, "_checkOverlap", &[tween, Number(0.0), zero_dur])?
                    }
                }));
                if u.send(this, "_checkOverlap", &[sibling, global_start, zero_dur])? == Number(0.0)
                {
                    u.put(
                        overlaps,
                        {
                            let prior = overlap_count;
                            overlap_count =
                                Number(f64::from(u.int(Number((u.number(prior)) + 1.0))));
                            prior
                        },
                        sibling,
                    )?;
                }
            } else if u.compare(
                u.get(sibling, "_startTime")?,
                cur_time,
                Comparison::LessEqual,
            ) && u.compare(
                u.plus(
                    u.get(sibling, "_startTime")?,
                    Number(
                        (u.number(u.send(sibling, "totalDuration", &[])?))
                            / (u.number(u.get(sibling, "_timeScale")?)),
                    ),
                ),
                cur_time,
                Comparison::Greater,
            ) && !(((u.truth(zero_dur)) || (!(u.truth(u.get(sibling, "_initted")?))))
                && (u.compare(
                    Number((u.number(cur_time)) - (u.number(u.get(sibling, "_startTime")?))),
                    Number(2e-10),
                    Comparison::LessEqual,
                )))
            {
                u.put(
                    overlaps,
                    {
                        let prior = overlap_count;
                        overlap_count = Number(f64::from(u.int(Number((u.number(prior)) + 1.0))));
                        prior
                    },
                    sibling,
                )?;
            }
        }
        i = Number(f64::from(u.int(overlap_count)));

        while u.compare(
            {
                i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                i
            },
            Number(-1.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            sibling = u.at(overlaps, i)?;
            if u.equals(mode, Number(2.0))
                && u.truth(u.send(sibling, "_kill", &[props, tween_target])?)
            {
                changed = Flag(true);
            }
            if ((mode != Number(2.0))
                || ((!(u.truth(u.get(sibling, "_firstPT")?)))
                    && (u.truth(u.get(sibling, "_initted")?))))
                && u.truth(u.send(sibling, "_enabled", &[Flag(false), Flag(false)])?)
            {
                changed = Flag(true);
            }
        }
        Ok(Flag(u.truth(changed)))
    }

    fn _check_overlap(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let tween = Value::arg(args, 0);
        let reference = Number(u.number(Value::arg(args, 1)));
        let zero_dur = Flag(u.truth(Value::arg(args, 2)));

        let mut tl = u.get(tween, "_timeline")?;
        let mut ts = Number(u.number(u.get(tl, "_timeScale")?));
        let mut t = Number(u.number(u.get(tween, "_startTime")?));
        let min = Number(1e-10);

        while u.truth(u.get(tl, "_timeline")?) {
            u.iteration()?;
            t = Number(u.number(u.plus(t, u.get(tl, "_startTime")?)));
            ts = Number((u.number(ts)) * (u.number(u.get(tl, "_timeScale")?)));
            if u.truth(u.get(tl, "_paused")?) {
                return Ok(Number(-100.0));
            }
            tl = u.get(tl, "_timeline")?;
        }
        t = Number((u.number(t)) / (u.number(ts)));
        Ok(Number(u.number(
            if u.compare(t, reference, Comparison::Greater) {
                Number((u.number(t)) - (u.number(reference)))
            } else {
                if ((u.truth(zero_dur)) && (u.equals(t, reference)))
                    || ((!(u.truth(u.get(tween, "_initted")?)))
                        && (u.compare(
                            Number((u.number(t)) - (u.number(reference))),
                            Number((2.0) * (u.number(min))),
                            Comparison::Less,
                        )))
                {
                    min
                } else {
                    if u.compare(
                        {
                            t = Number(u.number(u.plus(
                                t,
                                Number(
                                    ((u.number(u.send(tween, "totalDuration", &[])?))
                                        / (u.number(u.get(tween, "_timeScale")?)))
                                        / (u.number(ts)),
                                ),
                            )));
                            t
                        },
                        u.plus(reference, min),
                        Comparison::Greater,
                    ) {
                        Number(0.0)
                    } else {
                        Number(((u.number(t)) - (u.number(reference))) - (u.number(min)))
                    }
                }
            },
        )))
    }

    fn _init(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        let mut init_plugins = Flag(false);
        let mut pt: Value;
        let mut p: Value;
        let copy: Value;
        let immediate = Flag(u.truth(u.path(this, &["vars", "immediateRender"])?));
        if u.truth(u.path(this, &["vars", "startAt"])?) {
            if !u.get(this, "_startAt")?.missing() {
                u.send(
                    u.get(this, "_startAt")?,
                    "render",
                    &[Number(-1.0), Flag(true)],
                )?;
            }
            u.set(
                u.path(this, &["vars", "startAt"])?,
                "overwrite",
                Number(0.0),
            )?;
            u.set(
                u.path(this, &["vars", "startAt"])?,
                "immediateRender",
                Flag(true),
            )?;
            u.set(
                this,
                "_startAt",
                u.construct(
                    u.class("com.greensock.TweenLite")?,
                    &[
                        u.get(this, "target")?,
                        Number(0.0),
                        u.path(this, &["vars", "startAt"])?,
                    ],
                )?,
            )?;
            if u.truth(immediate) {
                if u.compare(u.get(this, "_time")?, Number(0.0), Comparison::Greater) {
                    u.set(this, "_startAt", Null)?;
                } else if u.get(this, "_duration")? != Number(0.0) {
                    return Ok(Undefined);
                }
            }
        } else if (u.truth(u.path(this, &["vars", "runBackwards"])?))
            && (u.get(this, "_duration")? != Number(0.0))
        {
            if !u.get(this, "_startAt")?.missing() {
                u.send(
                    u.get(this, "_startAt")?,
                    "render",
                    &[Number(-1.0), Flag(true)],
                )?;
                u.set(this, "_startAt", Null)?;
            } else {
                copy = u.record(&[]);
                {
                    let iteration_values = u.get(this, "vars")?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        p = u.coerce(key_of, Kind::String);
                        if !(u.has(
                            p,
                            u.get(u.class("com.greensock.TweenLite")?, "_reservedProps")?,
                        )) {
                            u.put(copy, p, u.at(u.get(this, "vars")?, p)?)?;
                        }
                    }
                }
                u.set(copy, "overwrite", Number(0.0))?;
                u.set(copy, "data", u.text("isFromStart"))?;
                u.set(
                    this,
                    "_startAt",
                    u.send(
                        u.class("com.greensock.TweenLite")?,
                        "to",
                        &[u.get(this, "target")?, Number(0.0), copy],
                    )?,
                )?;
                if !(u.truth(immediate)) {
                    u.send(
                        u.get(this, "_startAt")?,
                        "render",
                        &[Number(-1.0), Flag(true)],
                    )?;
                } else if u.get(this, "_time")? == Number(0.0) {
                    return Ok(Undefined);
                }
            }
        }
        if u.is(
            u.path(this, &["vars", "ease"])?,
            u.class("com.greensock.easing.Ease")?,
        ) {
            u.set(
                this,
                "_ease",
                if u.is(u.path(this, &["vars", "easeParams"])?, u.class("Array")?) {
                    u.send(
                        u.path(this, &["vars", "ease", "config"])?,
                        "apply",
                        &[
                            u.path(this, &["vars", "ease"])?,
                            u.path(this, &["vars", "easeParams"])?,
                        ],
                    )?
                } else {
                    u.path(this, &["vars", "ease"])?
                },
            )?;
        } else if u.type_of(u.path(this, &["vars", "ease"])?) == u.text("function") {
            u.set(
                this,
                "_ease",
                u.construct(
                    u.class("com.greensock.easing.Ease")?,
                    &[
                        u.path(this, &["vars", "ease"])?,
                        u.path(this, &["vars", "easeParams"])?,
                    ],
                )?,
            )?;
        } else {
            u.set(
                this,
                "_ease",
                u.get(u.class("com.greensock.TweenLite")?, "defaultEase")?,
            )?;
        }
        u.set(this, "_easeType", u.path(this, &["_ease", "_type"])?)?;
        u.set(this, "_easePower", u.path(this, &["_ease", "_power"])?)?;
        u.set(this, "_firstPT", Null)?;
        if u.truth(u.get(this, "_targets")?) {
            i = Number(f64::from(u.int(u.path(this, &["_targets", "length"])?)));

            while u.compare(
                {
                    i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                    i
                },
                Number(-1.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                if u.truth(u.send(
                    this,
                    "_initProps",
                    &[
                        u.at(u.get(this, "_targets")?, i)?,
                        u.put(u.get(this, "_propLookup")?, i, u.record(&[]))?,
                        u.at(u.get(this, "_siblings")?, i)?,
                        if u.truth(u.get(this, "_overwrittenProps")?) {
                            u.at(u.get(this, "_overwrittenProps")?, i)?
                        } else {
                            Null
                        },
                    ],
                )?) {
                    init_plugins = Flag(true);
                }
            }
        } else {
            init_plugins = Flag(u.truth(u.send(
                this,
                "_initProps",
                &[
                    u.get(this, "target")?,
                    u.get(this, "_propLookup")?,
                    u.get(this, "_siblings")?,
                    u.get(this, "_overwrittenProps")?,
                ],
            )?));
        }
        if u.truth(init_plugins) {
            u.send(
                u.class("com.greensock.TweenLite")?,
                "_onPluginEvent",
                &[u.text("_onInitAllProps"), this],
            )?;
        }
        if u.truth(u.get(this, "_overwrittenProps")?)
            && u.get(this, "_firstPT")?.missing()
            && u.type_of(u.get(this, "target")?) != u.text("function")
        {
            u.send(this, "_enabled", &[Flag(false), Flag(false)])?;
        }
        if u.truth(u.path(this, &["vars", "runBackwards"])?) {
            pt = u.get(this, "_firstPT")?;

            while u.truth(pt) {
                u.iteration()?;
                {
                    let target_obj = pt;
                    u.set(
                        target_obj,
                        "s",
                        u.plus(u.get(target_obj, "s")?, u.get(pt, "c")?),
                    )?
                };
                u.set(pt, "c", Number(-(u.number(u.get(pt, "c")?))))?;
                pt = u.get(pt, "_next")?;
            }
        }
        u.set(this, "_onUpdate", u.path(this, &["vars", "onUpdate"])?)?;
        u.set(this, "_initted", Flag(true))?;
        Ok(Undefined)
    }

    fn _init_props(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let prop_lookup = Value::arg(args, 1);
        let siblings = Value::arg(args, 2);
        let overwritten_props = Value::arg(args, 3);

        let mut p: Value;
        let mut i: Value;
        let mut init_plugins = Flag(false);
        let mut plugin: Value;
        let mut val: Value;
        let vars = u.get(this, "vars")?;
        if target.missing() {
            return Ok(Flag(false));
        }
        {
            let iteration_values = vars;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                p = u.coerce(key_of, Kind::String);
                val = u.at(vars, p)?;
                if u.has(
                    p,
                    u.get(u.class("com.greensock.TweenLite")?, "_reservedProps")?,
                ) {
                    if u.is(val, u.class("Array")?)
                        && u.send(
                            u.send(val, "join", &[u.text("")])?,
                            "indexOf",
                            &[u.text("{self}")],
                        )? != Number(-1.0)
                    {
                        u.put(
                            vars,
                            p,
                            u.send(this, "_swapSelfInParams", &[u.cast(val, u.class("Array")?)])?,
                        )?;
                    }
                } else if (u.has(p, u.get(u.class("com.greensock.TweenLite")?, "_plugins")?))
                    && (u.truth(u.send(
                        {
                            plugin = u.construct(
                                u.at(u.get(u.class("com.greensock.TweenLite")?, "_plugins")?, p)?,
                                &[],
                            )?;
                            plugin
                        },
                        "_onInitTween",
                        &[target, val, this],
                    )?))
                {
                    u.set(
                        this,
                        "_firstPT",
                        u.construct(
                            u.class("com.greensock.core.PropTween")?,
                            &[
                                plugin,
                                u.text("setRatio"),
                                Number(0.0),
                                Number(1.0),
                                p,
                                Flag(true),
                                u.get(this, "_firstPT")?,
                                u.get(plugin, "_priority")?,
                            ],
                        )?,
                    )?;
                    i = Number(f64::from(
                        u.int(u.path(plugin, &["_overwriteProps", "length"])?),
                    ));

                    while u.compare(
                        {
                            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                            i
                        },
                        Number(-1.0),
                        Comparison::Greater,
                    ) {
                        u.iteration()?;
                        u.put(
                            prop_lookup,
                            u.at(u.get(plugin, "_overwriteProps")?, i)?,
                            u.get(this, "_firstPT")?,
                        )?;
                    }
                    if (u.truth(u.get(plugin, "_priority")?))
                        || (u.has(u.text("_onInitAllProps"), plugin))
                    {
                        init_plugins = Flag(true);
                    }
                    if (u.has(u.text("_onDisable"), plugin)) || (u.has(u.text("_onEnable"), plugin))
                    {
                        u.set(this, "_notifyPluginsOfEnabled", Flag(true))?;
                    }
                } else {
                    u.set(
                        this,
                        "_firstPT",
                        u.put(
                            prop_lookup,
                            p,
                            u.construct(
                                u.class("com.greensock.core.PropTween")?,
                                &[
                                    target,
                                    p,
                                    Number(0.0),
                                    Number(1.0),
                                    p,
                                    Flag(false),
                                    u.get(this, "_firstPT")?,
                                ],
                            )?,
                        )?,
                    )?;
                    u.set(
                        u.get(this, "_firstPT")?,
                        "s",
                        if !(u.truth(u.path(this, &["_firstPT", "f"])?)) {
                            Number(u.number(u.at(target, p)?))
                        } else {
                            u.call(
                                u.at(
                                    target,
                                    if (u.truth(u.send(p, "indexOf", &[u.text("set")])?))
                                        || (!(u.has(
                                            u.plus(
                                                u.text("get"),
                                                u.send(p, "substr", &[Number(3.0)])?,
                                            ),
                                            target,
                                        )))
                                    {
                                        p
                                    } else {
                                        u.plus(u.text("get"), u.send(p, "substr", &[Number(3.0)])?)
                                    },
                                )?,
                                &[],
                            )?
                        },
                    )?;
                    u.set(
                        u.get(this, "_firstPT")?,
                        "c",
                        if u.type_of(val) == u.text("number") {
                            Number((u.number(val)) - (u.number(u.path(this, &["_firstPT", "s"])?)))
                        } else {
                            if (u.type_of(val) == u.text("string"))
                                && (u.send(val, "charAt", &[Number(1.0)])? == u.text("="))
                            {
                                Number(
                                    (f64::from(u.int(u.plus(
                                        u.send(val, "charAt", &[Number(0.0)])?,
                                        u.text("1"),
                                    )))) * (u.number(u.send(val, "substr", &[Number(2.0)])?)),
                                )
                            } else {
                                {
                                    let test = Number(u.number(val));
                                    if u.truth(test) { test } else { Number(0.0) }
                                }
                            }
                        },
                    )?;
                }
            }
        }
        if u.truth(overwritten_props)
            && u.truth(u.send(this, "_kill", &[overwritten_props, target])?)
        {
            return Ok(Flag(u.truth(u.send(
                this,
                "_initProps",
                &[target, prop_lookup, siblings, overwritten_props],
            )?)));
        }
        if u.compare(u.get(this, "_overwrite")?, Number(1.0), Comparison::Greater)
            && !u.get(this, "_firstPT")?.missing()
            && u.compare(u.get(siblings, "length")?, Number(1.0), Comparison::Greater)
            && u.truth(u.send(
                u.class("com.greensock.TweenLite")?,
                "_applyOverwrite",
                &[
                    target,
                    this,
                    prop_lookup,
                    u.get(this, "_overwrite")?,
                    siblings,
                ],
            )?)
        {
            u.send(this, "_kill", &[prop_lookup, target])?;
            return Ok(Flag(u.truth(u.send(
                this,
                "_initProps",
                &[target, prop_lookup, siblings, overwritten_props],
            )?)));
        }
        Ok(Flag(u.truth(init_plugins)))
    }

    fn render(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let time = Number(u.number(Value::arg(args, 0)));
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let mut force = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let mut is_complete = Flag(false);
        let mut callback = Null;

        let mut raw_prev_time = Number(f64::NAN);

        let mut r: Value;
        let prev_time = Number(u.number(u.get(this, "_time")?));
        if u.compare(time, u.get(this, "_duration")?, Comparison::GreaterEqual) {
            u.set(
                this,
                "_totalTime",
                u.set(this, "_time", u.get(this, "_duration")?)?,
            )?;
            u.set(
                this,
                "ratio",
                if u.truth(u.path(this, &["_ease", "_calcEnd"])?) {
                    u.send(u.get(this, "_ease")?, "getRatio", &[Number(1.0)])?
                } else {
                    Number(1.0)
                },
            )?;
            if !(u.truth(u.get(this, "_reversed")?)) {
                is_complete = Flag(true);
                callback = u.text("onComplete");
            }
            if u.equals(u.get(this, "_duration")?, Number(0.0)) {
                raw_prev_time = Number(u.number(u.get(this, "_rawPrevTime")?));
                if (((time == Number(0.0))
                    || (u.compare(raw_prev_time, Number(0.0), Comparison::Less)))
                    || (raw_prev_time
                        == u.get(u.class("com.greensock.core.Animation")?, "_tinyNum")?))
                    && raw_prev_time != time
                {
                    force = Flag(true);
                    if u.compare(
                        raw_prev_time,
                        u.get(u.class("com.greensock.core.Animation")?, "_tinyNum")?,
                        Comparison::Greater,
                    ) {
                        callback = u.text("onReverseComplete");
                    }
                }
                u.set(this, "_rawPrevTime", {
                    raw_prev_time = Number(u.number(
                        if (!(u.truth(suppress_events))) || (time != Number(0.0)) {
                            time
                        } else {
                            u.get(u.class("com.greensock.core.Animation")?, "_tinyNum")?
                        },
                    ));
                    raw_prev_time
                })?;
            }
        } else if u.compare(time, Number(1e-7), Comparison::Less) {
            u.set(this, "_totalTime", u.set(this, "_time", Number(0.0))?)?;
            u.set(
                this,
                "ratio",
                if u.truth(u.path(this, &["_ease", "_calcEnd"])?) {
                    u.send(u.get(this, "_ease")?, "getRatio", &[Number(0.0)])?
                } else {
                    Number(0.0)
                },
            )?;
            if (!u.equals(prev_time, Number(0.0)))
                || ((u.equals(u.get(this, "_duration")?, Number(0.0)))
                    && (u.compare(
                        u.get(this, "_rawPrevTime")?,
                        u.get(u.class("com.greensock.core.Animation")?, "_tinyNum")?,
                        Comparison::Greater,
                    )))
            {
                callback = u.text("onReverseComplete");
                is_complete = Flag(u.truth(u.get(this, "_reversed")?));
            }
            if u.compare(time, Number(0.0), Comparison::Less) {
                u.set(this, "_active", Flag(false))?;
                if u.equals(u.get(this, "_duration")?, Number(0.0)) {
                    if u.compare(
                        u.get(this, "_rawPrevTime")?,
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ) {
                        force = Flag(true);
                    }
                    u.set(this, "_rawPrevTime", {
                        raw_prev_time = Number(u.number(
                            if (!(u.truth(suppress_events))) || (time != Number(0.0)) {
                                time
                            } else {
                                u.get(u.class("com.greensock.core.Animation")?, "_tinyNum")?
                            },
                        ));
                        raw_prev_time
                    })?;
                }
            } else if !(u.truth(u.get(this, "_initted")?)) {
                force = Flag(true);
            }
        } else {
            u.set(this, "_totalTime", u.set(this, "_time", time)?)?;
            if u.truth(u.get(this, "_easeType")?) {
                r = Number((u.number(time)) / (u.number(u.get(this, "_duration")?)));
                if (u.equals(u.get(this, "_easeType")?, Number(1.0)))
                    || ((u.equals(u.get(this, "_easeType")?, Number(3.0)))
                        && (u.compare(r, Number(0.5), Comparison::GreaterEqual)))
                {
                    r = Number((1.0) - (u.number(r)));
                }
                if u.equals(u.get(this, "_easeType")?, Number(3.0)) {
                    r = Number((u.number(r)) * (2.0));
                }
                if u.equals(u.get(this, "_easePower")?, Number(1.0)) {
                    r = Number((u.number(r)) * (u.number(r)));
                } else if u.equals(u.get(this, "_easePower")?, Number(2.0)) {
                    r = Number((u.number(r)) * ((u.number(r)) * (u.number(r))));
                } else if u.equals(u.get(this, "_easePower")?, Number(3.0)) {
                    r = Number((u.number(r)) * (((u.number(r)) * (u.number(r))) * (u.number(r))));
                } else if u.equals(u.get(this, "_easePower")?, Number(4.0)) {
                    r = Number(
                        (u.number(r))
                            * ((((u.number(r)) * (u.number(r))) * (u.number(r))) * (u.number(r))),
                    );
                }
                if u.equals(u.get(this, "_easeType")?, Number(1.0)) {
                    u.set(this, "ratio", Number((1.0) - (u.number(r))))?;
                } else if u.equals(u.get(this, "_easeType")?, Number(2.0)) {
                    u.set(this, "ratio", r)?;
                } else if u.compare(
                    Number((u.number(time)) / (u.number(u.get(this, "_duration")?))),
                    Number(0.5),
                    Comparison::Less,
                ) {
                    u.set(this, "ratio", Number((u.number(r)) / (2.0)))?;
                } else {
                    u.set(this, "ratio", Number((1.0) - ((u.number(r)) / (2.0))))?;
                }
            } else {
                u.set(
                    this,
                    "ratio",
                    u.send(
                        u.get(this, "_ease")?,
                        "getRatio",
                        &[Number(
                            (u.number(time)) / (u.number(u.get(this, "_duration")?)),
                        )],
                    )?,
                )?;
            }
        }
        if (u.equals(u.get(this, "_time")?, prev_time)) && (!(u.truth(force))) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_initted")?)) {
            u.send(this, "_init", &[])?;
            if (!(u.truth(u.get(this, "_initted")?))) || (u.truth(u.get(this, "_gc")?)) {
                return Ok(Undefined);
            }
            if (u.truth(u.get(this, "_time")?)) && (!(u.truth(is_complete))) {
                u.set(
                    this,
                    "ratio",
                    u.send(
                        u.get(this, "_ease")?,
                        "getRatio",
                        &[Number(
                            (u.number(u.get(this, "_time")?))
                                / (u.number(u.get(this, "_duration")?)),
                        )],
                    )?,
                )?;
            } else if (u.truth(is_complete)) && (u.truth(u.path(this, &["_ease", "_calcEnd"])?)) {
                u.set(
                    this,
                    "ratio",
                    u.send(
                        u.get(this, "_ease")?,
                        "getRatio",
                        &[if u.get(this, "_time")? == Number(0.0) {
                            Number(0.0)
                        } else {
                            Number(1.0)
                        }],
                    )?,
                )?;
            }
        }
        if !(u.truth(u.get(this, "_active")?))
            && ((!(u.truth(u.get(this, "_paused")?))) && (u.get(this, "_time")? != prev_time))
            && (u.compare(time, Number(0.0), Comparison::GreaterEqual))
        {
            u.set(this, "_active", Flag(true))?;
        }
        if u.equals(prev_time, Number(0.0)) {
            if !u.get(this, "_startAt")?.missing() {
                if u.compare(time, Number(0.0), Comparison::GreaterEqual) {
                    u.send(
                        u.get(this, "_startAt")?,
                        "render",
                        &[time, suppress_events, force],
                    )?;
                } else if !(u.truth(callback)) {
                    callback = u.text("_dummyGS");
                }
            }
            if u.truth(u.path(this, &["vars", "onStart"])?)
                && ((!u.equals(u.get(this, "_time")?, Number(0.0)))
                    || (u.equals(u.get(this, "_duration")?, Number(0.0))))
                && !(u.truth(suppress_events))
            {
                u.send(
                    u.path(this, &["vars", "onStart"])?,
                    "apply",
                    &[Null, u.path(this, &["vars", "onStartParams"])?],
                )?;
            }
        }
        let mut pt = u.get(this, "_firstPT")?;

        while u.truth(pt) {
            u.iteration()?;
            if u.truth(u.get(pt, "f")?) {
                u.call(
                    u.at(u.get(pt, "t")?, u.get(pt, "p")?)?,
                    &[u.plus(
                        Number((u.number(u.get(pt, "c")?)) * (u.number(u.get(this, "ratio")?))),
                        u.get(pt, "s")?,
                    )],
                )?;
            } else {
                u.put(
                    u.get(pt, "t")?,
                    u.get(pt, "p")?,
                    u.plus(
                        Number((u.number(u.get(pt, "c")?)) * (u.number(u.get(this, "ratio")?))),
                        u.get(pt, "s")?,
                    ),
                )?;
            }
            pt = u.get(pt, "_next")?;
        }
        if !u.get(this, "_onUpdate")?.missing() {
            if ((u.compare(time, Number(0.0), Comparison::Less))
                && (!u.get(this, "_startAt")?.missing()))
                && (!u.equals(u.get(this, "_startTime")?, Number(0.0)))
            {
                u.send(
                    u.get(this, "_startAt")?,
                    "render",
                    &[time, suppress_events, force],
                )?;
            }
            if !(u.truth(suppress_events))
                && ((u.get(this, "_time")? != prev_time) || (u.truth(is_complete)))
            {
                u.send(
                    u.get(this, "_onUpdate")?,
                    "apply",
                    &[Null, u.path(this, &["vars", "onUpdateParams"])?],
                )?;
            }
        }
        if u.truth(callback) && !(u.truth(u.get(this, "_gc")?)) {
            if (((u.compare(time, Number(0.0), Comparison::Less))
                && (!u.get(this, "_startAt")?.missing()))
                && (u.get(this, "_onUpdate")?.missing()))
                && (!u.equals(u.get(this, "_startTime")?, Number(0.0)))
            {
                u.send(
                    u.get(this, "_startAt")?,
                    "render",
                    &[time, suppress_events, force],
                )?;
            }
            if u.truth(is_complete) {
                if u.truth(u.path(this, &["_timeline", "autoRemoveChildren"])?) {
                    u.send(this, "_enabled", &[Flag(false), Flag(false)])?;
                }
                u.set(this, "_active", Flag(false))?;
            }
            if !(u.truth(suppress_events)) && u.truth(u.at(u.get(this, "vars")?, callback)?) {
                u.send(
                    u.at(u.get(this, "vars")?, callback)?,
                    "apply",
                    &[
                        Null,
                        u.at(u.get(this, "vars")?, u.plus(callback, u.text("Params")))?,
                    ],
                )?;
            }
            if ((u.get(this, "_duration")? == Number(0.0))
                && (u.get(this, "_rawPrevTime")?
                    == u.get(u.class("com.greensock.core.Animation")?, "_tinyNum")?))
                && (raw_prev_time != u.get(u.class("com.greensock.core.Animation")?, "_tinyNum")?)
            {
                u.set(this, "_rawPrevTime", Number(0.0))?;
            }
        }
        Ok(Undefined)
    }

    fn _kill(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut vars = args.first().copied().unwrap_or(Null);
        let mut target = args.get(1).copied().unwrap_or(Null);
        let mut i: Value;
        let mut overwritten_props = Null;
        let mut p: Value;
        let mut pt: Value;
        let mut prop_lookup = Null;
        let mut changed = Flag(false);
        let kill_props: Value;
        let record: Value;
        if vars == u.text("all") {
            vars = Null;
        }
        if vars.missing() && ((target.missing()) || (u.equals(target, u.get(this, "target")?))) {
            return Ok(Flag(u.truth(u.send(
                this,
                "_enabled",
                &[Flag(false), Flag(false)],
            )?)));
        }
        target = {
            let test = {
                let test = target;
                if u.truth(test) {
                    test
                } else {
                    u.get(this, "_targets")?
                }
            };
            if u.truth(test) {
                test
            } else {
                u.get(this, "target")?
            }
        };
        if (u.is(target, u.class("Array")?))
            && (u.type_of(u.at(target, Number(0.0))?) == u.text("object"))
        {
            i = Number(f64::from(u.int(u.get(target, "length")?)));

            while u.compare(
                {
                    i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                    i
                },
                Number(-1.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                if u.truth(u.send(this, "_kill", &[vars, u.at(target, i)?])?) {
                    changed = Flag(true);
                }
            }
        } else {
            if u.truth(u.get(this, "_targets")?) {
                i = Number(f64::from(u.int(u.path(this, &["_targets", "length"])?)));

                while u.compare(
                    {
                        i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                        i
                    },
                    Number(-1.0),
                    Comparison::Greater,
                ) {
                    u.iteration()?;
                    if target == u.at(u.get(this, "_targets")?, i)? {
                        prop_lookup = {
                            let test = u.at(u.get(this, "_propLookup")?, i)?;
                            if u.truth(test) { test } else { u.record(&[]) }
                        };
                        u.set(this, "_overwrittenProps", {
                            let test = u.get(this, "_overwrittenProps")?;
                            if u.truth(test) { test } else { u.list(&[]) }
                        })?;
                        overwritten_props = u.put(
                            u.get(this, "_overwrittenProps")?,
                            i,
                            if u.truth(vars) {
                                {
                                    let test = u.at(u.get(this, "_overwrittenProps")?, i)?;
                                    if u.truth(test) { test } else { u.record(&[]) }
                                }
                            } else {
                                u.text("all")
                            },
                        )?;
                        break;
                    }
                }
            } else {
                if target != u.get(this, "target")? {
                    return Ok(Flag(false));
                }
                prop_lookup = u.get(this, "_propLookup")?;
                overwritten_props = u.set(
                    this,
                    "_overwrittenProps",
                    if u.truth(vars) {
                        {
                            let test = u.get(this, "_overwrittenProps")?;
                            if u.truth(test) { test } else { u.record(&[]) }
                        }
                    } else {
                        u.text("all")
                    },
                )?;
            }
            if u.truth(prop_lookup) {
                kill_props = {
                    let test = vars;
                    if u.truth(test) { test } else { prop_lookup }
                };
                record = Flag(u.truth({
                    let test = {
                        let test = {
                            let test = Flag(!u.equals(vars, overwritten_props));
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(!u.equals(overwritten_props, u.text("all")))
                            }
                        };
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(!u.equals(vars, prop_lookup))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        {
                            let test = Flag(!u.equals(u.type_of(vars), u.text("object")));
                            if u.truth(test) {
                                test
                            } else {
                                Flag(!u.equals(u.get(vars, "_tempKill")?, Flag(true)))
                            }
                        }
                    }
                }));
                {
                    let iteration_values = kill_props;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        p = u.coerce(key_of, Kind::String);
                        pt = u.at(prop_lookup, p)?;
                        if !pt.missing() {
                            if (u.truth(u.get(pt, "pg")?))
                                && (u.truth(u.send(u.get(pt, "t")?, "_kill", &[kill_props])?))
                            {
                                changed = Flag(true);
                            }
                            if (!(u.truth(u.get(pt, "pg")?)))
                                || (u.path(pt, &["t", "_overwriteProps", "length"])? == Number(0.0))
                            {
                                if u.truth(u.get(pt, "_prev")?) {
                                    u.set(u.get(pt, "_prev")?, "_next", u.get(pt, "_next")?)?;
                                } else if u.equals(pt, u.get(this, "_firstPT")?) {
                                    u.set(this, "_firstPT", u.get(pt, "_next")?)?;
                                }
                                if u.truth(u.get(pt, "_next")?) {
                                    u.set(u.get(pt, "_next")?, "_prev", u.get(pt, "_prev")?)?;
                                }
                                u.set(pt, "_next", u.set(pt, "_prev", Null)?)?;
                            }
                            u.remove(prop_lookup, p)?;
                        }
                        if u.truth(record) {
                            u.put(overwritten_props, p, Number(1.0))?;
                        }
                    }
                }
                if (u.get(this, "_firstPT")?.missing()) && (u.truth(u.get(this, "_initted")?)) {
                    u.send(this, "_enabled", &[Flag(false), Flag(false)])?;
                }
            }
        }
        Ok(Flag(u.truth(changed)))
    }

    fn invalidate(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_notifyPluginsOfEnabled")?) {
            u.send(
                u.class("com.greensock.TweenLite")?,
                "_onPluginEvent",
                &[u.text("_onDisable"), this],
            )?;
        }
        u.set(this, "_firstPT", Null)?;
        u.set(this, "_overwrittenProps", Null)?;
        u.set(this, "_onUpdate", Null)?;
        u.set(this, "_startAt", Null)?;
        u.set(
            this,
            "_initted",
            u.set(
                this,
                "_active",
                u.set(this, "_notifyPluginsOfEnabled", Flag(false))?,
            )?,
        )?;
        u.set(
            this,
            "_propLookup",
            if u.truth(u.get(this, "_targets")?) {
                u.record(&[])
            } else {
                u.list(&[])
            },
        )?;
        Ok(this)
    }

    fn _enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let enabled = Flag(u.truth(Value::arg(args, 0)));
        let ignore_timeline = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let mut i: Value;
        if (u.truth(enabled)) && (u.truth(u.get(this, "_gc")?)) {
            if u.truth(u.get(this, "_targets")?) {
                i = Number(f64::from(u.int(u.path(this, &["_targets", "length"])?)));

                while u.compare(
                    {
                        i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                        i
                    },
                    Number(-1.0),
                    Comparison::Greater,
                ) {
                    u.iteration()?;
                    u.put(
                        u.get(this, "_siblings")?,
                        i,
                        u.send(
                            u.class("com.greensock.TweenLite")?,
                            "_register",
                            &[u.at(u.get(this, "_targets")?, i)?, this, Flag(true)],
                        )?,
                    )?;
                }
            } else {
                u.set(
                    this,
                    "_siblings",
                    u.send(
                        u.class("com.greensock.TweenLite")?,
                        "_register",
                        &[u.get(this, "target")?, this, Flag(true)],
                    )?,
                )?;
            }
        }
        u.base_send(
            this,
            "com.greensock.core.Animation",
            "_enabled",
            &[enabled, ignore_timeline],
        )?;
        if u.truth(u.get(this, "_notifyPluginsOfEnabled")?) && !u.get(this, "_firstPT")?.missing() {
            return Ok(Flag(u.truth(u.send(
                u.class("com.greensock.TweenLite")?,
                "_onPluginEvent",
                &[
                    if u.truth(enabled) {
                        u.text("_onEnable")
                    } else {
                        u.text("_onDisable")
                    },
                    this,
                ],
            )?)));
        }
        Ok(Flag(false))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "version", u.text("12.1.3"))?;
        u.set(
            this,
            "defaultEase",
            u.construct(
                u.class("com.greensock.easing.Ease")?,
                &[Null, Null, Number(1.0), Number(1.0)],
            )?,
        )?;
        u.set(this, "defaultOverwrite", u.text("auto"))?;
        u.set(
            this,
            "ticker",
            u.get(u.class("com.greensock.core.Animation")?, "ticker")?,
        )?;
        u.set(this, "_plugins", u.record(&[]))?;
        u.set(
            this,
            "_tweenLookup",
            u.construct(u.class("Dictionary")?, &[Flag(false)])?,
        )?;
        u.set(
            this,
            "_reservedProps",
            u.record(&[
                ("ease", Number(1.0)),
                ("delay", Number(1.0)),
                ("overwrite", Number(1.0)),
                ("onComplete", Number(1.0)),
                ("onCompleteParams", Number(1.0)),
                ("onCompleteScope", Number(1.0)),
                ("useFrames", Number(1.0)),
                ("runBackwards", Number(1.0)),
                ("startAt", Number(1.0)),
                ("onUpdate", Number(1.0)),
                ("onUpdateParams", Number(1.0)),
                ("onUpdateScope", Number(1.0)),
                ("onStart", Number(1.0)),
                ("onStartParams", Number(1.0)),
                ("onStartScope", Number(1.0)),
                ("onReverseComplete", Number(1.0)),
                ("onReverseCompleteParams", Number(1.0)),
                ("onReverseCompleteScope", Number(1.0)),
                ("onRepeat", Number(1.0)),
                ("onRepeatParams", Number(1.0)),
                ("onRepeatScope", Number(1.0)),
                ("easeParams", Number(1.0)),
                ("yoyo", Number(1.0)),
                ("onCompleteListener", Number(1.0)),
                ("onUpdateListener", Number(1.0)),
                ("onStartListener", Number(1.0)),
                ("onReverseCompleteListener", Number(1.0)),
                ("onRepeatListener", Number(1.0)),
                ("orientToBezier", Number(1.0)),
                ("immediateRender", Number(1.0)),
                ("repeat", Number(1.0)),
                ("repeatDelay", Number(1.0)),
                ("data", Number(1.0)),
                ("paused", Number(1.0)),
                ("reversed", Number(1.0)),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target_value = Value::arg(args, 0);
        let duration = Number(u.number(Value::arg(args, 1)));
        let vars = Value::arg(args, 2);
        let mut i: Value;
        u.base_init(this, "com.greensock.core.Animation", &[duration, vars])?;
        if target_value.missing() {
            return Err(Fault::Rejected);
        }
        if !(u.truth(u.get(u.class("com.greensock.TweenLite")?, "_overwriteLookup")?)) {
            u.set(
                u.class("com.greensock.TweenLite")?,
                "_overwriteLookup",
                u.record(&[
                    ("none", Number(0.0)),
                    ("all", Number(1.0)),
                    ("auto", Number(2.0)),
                    ("concurrent", Number(3.0)),
                    ("allOnStart", Number(4.0)),
                    ("preexisting", Number(5.0)),
                    ("true", Number(1.0)),
                    ("false", Number(0.0)),
                ]),
            )?;
            u.send(
                u.get(u.class("com.greensock.TweenLite")?, "ticker")?,
                "addEventListener",
                &[
                    u.text("enterFrame"),
                    u.get(u.class("com.greensock.TweenLite")?, "_dumpGarbage")?,
                    Flag(false),
                    Number(-1.0),
                    Flag(true),
                ],
            )?;
        }
        u.set(this, "ratio", Number(0.0))?;
        u.set(this, "target", target_value)?;
        u.set(
            this,
            "_ease",
            u.get(u.class("com.greensock.TweenLite")?, "defaultEase")?,
        )?;
        u.set(
            this,
            "_overwrite",
            if !(u.has(u.text("overwrite"), u.get(this, "vars")?)) {
                u.at(
                    u.get(u.class("com.greensock.TweenLite")?, "_overwriteLookup")?,
                    u.get(u.class("com.greensock.TweenLite")?, "defaultOverwrite")?,
                )?
            } else {
                if u.type_of(u.path(this, &["vars", "overwrite"])?) == u.text("number") {
                    Number(f64::from(
                        (u.int(u.path(this, &["vars", "overwrite"])?)).wrapping_shr(0_i32 as u32),
                    ))
                } else {
                    u.at(
                        u.get(u.class("com.greensock.TweenLite")?, "_overwriteLookup")?,
                        u.path(this, &["vars", "overwrite"])?,
                    )?
                }
            },
        )?;
        if (u.is(u.get(this, "target")?, u.class("Array")?))
            && (u.type_of(u.at(u.get(this, "target")?, Number(0.0))?) == u.text("object"))
        {
            u.set(
                this,
                "_targets",
                u.send(u.get(this, "target")?, "concat", &[])?,
            )?;
            u.set(this, "_propLookup", u.list(&[]))?;
            u.set(this, "_siblings", u.list(&[]))?;
            i = Number(f64::from(u.int(u.path(this, &["_targets", "length"])?)));

            while u.compare(
                {
                    i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                    i
                },
                Number(-1.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                u.put(
                    u.get(this, "_siblings")?,
                    i,
                    u.send(
                        u.class("com.greensock.TweenLite")?,
                        "_register",
                        &[u.at(u.get(this, "_targets")?, i)?, this, Flag(false)],
                    )?,
                )?;
                if u.equals(u.get(this, "_overwrite")?, Number(1.0))
                    && u.compare(
                        u.get(u.at(u.get(this, "_siblings")?, i)?, "length")?,
                        Number(1.0),
                        Comparison::Greater,
                    )
                {
                    u.send(
                        u.class("com.greensock.TweenLite")?,
                        "_applyOverwrite",
                        &[
                            u.at(u.get(this, "_targets")?, i)?,
                            this,
                            Null,
                            Number(1.0),
                            u.at(u.get(this, "_siblings")?, i)?,
                        ],
                    )?;
                }
            }
        } else {
            u.set(this, "_propLookup", u.record(&[]))?;
            u.set(
                this,
                "_siblings",
                u.at(
                    u.get(u.class("com.greensock.TweenLite")?, "_tweenLookup")?,
                    target_value,
                )?,
            )?;
            if u.get(this, "_siblings")?.missing() {
                u.set(
                    this,
                    "_siblings",
                    u.put(
                        u.get(u.class("com.greensock.TweenLite")?, "_tweenLookup")?,
                        target_value,
                        u.list(&[this]),
                    )?,
                )?;
            } else {
                u.put(
                    u.get(this, "_siblings")?,
                    u.path(this, &["_siblings", "length"])?,
                    this,
                )?;
                if u.equals(u.get(this, "_overwrite")?, Number(1.0)) {
                    u.send(
                        u.class("com.greensock.TweenLite")?,
                        "_applyOverwrite",
                        &[
                            target_value,
                            this,
                            Null,
                            Number(1.0),
                            u.get(this, "_siblings")?,
                        ],
                    )?;
                }
            }
        }
        if (u.truth(u.path(this, &["vars", "immediateRender"])?))
            || (((u.equals(duration, Number(0.0)))
                && (u.equals(u.get(this, "_delay")?, Number(0.0))))
                && (!u.equals(u.path(this, &["vars", "immediateRender"])?, Flag(false))))
        {
            u.send(
                this,
                "render",
                &[
                    Number(-(u.number(u.get(this, "_delay")?))),
                    Flag(false),
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }
}
