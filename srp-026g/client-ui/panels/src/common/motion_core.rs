use super::*;

pub mod animation {
    use super::*;
    pub const ANIMATION: Panel = Panel {
        name: "com.greensock.core.Animation",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("version", Kind::String),
            Field("ticker", Kind::Reference),
            Field("_rootTimeline", Kind::Reference),
            Field("_rootFramesTimeline", Kind::Reference),
            Field("_rootFrame", Kind::Number),
            Field("_tickEvent", Kind::Reference),
            Field("_tinyNum", Kind::Number),
            Method("_updateRoot", _update_root),
        ],
        instance: &[
            Field("_onUpdate", Kind::Reference),
            Field("_delay", Kind::Number),
            Field("_rawPrevTime", Kind::Number),
            Field("_active", Kind::Boolean),
            Field("_gc", Kind::Boolean),
            Field("_initted", Kind::Boolean),
            Field("_startTime", Kind::Number),
            Field("_time", Kind::Number),
            Field("_totalTime", Kind::Number),
            Field("_duration", Kind::Number),
            Field("_totalDuration", Kind::Number),
            Field("_pauseTime", Kind::Number),
            Field("_timeScale", Kind::Number),
            Field("_reversed", Kind::Boolean),
            Field("_timeline", Kind::Reference),
            Field("_dirty", Kind::Boolean),
            Field("_paused", Kind::Boolean),
            Field("_next", Kind::Reference),
            Field("_prev", Kind::Reference),
            Field("vars", Kind::Reference),
            Field("timeline", Kind::Reference),
            Field("data", Kind::Any),
            Method("play", play),
            Method("pause", pause),
            Method("resume", resume),
            Method("seek", seek),
            Method("restart", restart),
            Method("reverse", reverse),
            Method("render", render),
            Method("invalidate", invalidate),
            Method("isActive", is_active),
            Method("_enabled", _enabled),
            Method("_kill", _kill),
            Method("kill", kill),
            Method("_uncache", _uncache),
            Method("_swapSelfInParams", _swap_self_in_params),
            Method("eventCallback", event_callback),
            Method("delay", delay),
            Method("duration", duration),
            Method("totalDuration", total_duration),
            Method("time", time),
            Method("totalTime", total_time),
            Method("progress", progress),
            Method("totalProgress", total_progress),
            Method("startTime", start_time),
            Method("timeScale", time_scale),
            Method("reversed", reversed),
            Method("paused", paused),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn _update_root(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_rootFrame",
            Number((u.number(u.get(this, "_rootFrame")?)) + 1.0),
        )?;
        u.send(
            u.get(this, "_rootTimeline")?,
            "render",
            &[
                Number(
                    (((u.number(u.builtin(Builtin::Time, &[])?)) / (1000.0))
                        - (u.number(u.path(this, &["_rootTimeline", "_startTime"])?)))
                        * (u.number(u.path(this, &["_rootTimeline", "_timeScale"])?)),
                ),
                Flag(false),
                Flag(false),
            ],
        )?;
        u.send(
            u.get(this, "_rootFramesTimeline")?,
            "render",
            &[
                Number(
                    ((u.number(u.get(this, "_rootFrame")?))
                        - (u.number(u.path(this, &["_rootFramesTimeline", "_startTime"])?)))
                        * (u.number(u.path(this, &["_rootFramesTimeline", "_timeScale"])?)),
                ),
                Flag(false),
                Flag(false),
            ],
        )?;
        u.send(
            u.get(this, "ticker")?,
            "dispatchEvent",
            &[u.get(this, "_tickEvent")?],
        )?;
        Ok(Undefined)
    }

    fn play(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let from = args.first().copied().unwrap_or(Null);
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        if u.truth(u.get(u.list(args), "length")?) {
            u.send(this, "seek", &[from, suppress_events])?;
        }
        u.send(this, "reversed", &[Flag(false)])?;
        u.send(this, "paused", &[Flag(false)])
    }

    fn pause(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let at_time = args.first().copied().unwrap_or(Null);
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        if u.truth(u.get(u.list(args), "length")?) {
            u.send(this, "seek", &[at_time, suppress_events])?;
        }
        u.send(this, "paused", &[Flag(true)])
    }

    fn resume(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let from = args.first().copied().unwrap_or(Null);
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        if u.truth(u.get(u.list(args), "length")?) {
            u.send(this, "seek", &[from, suppress_events])?;
        }
        u.send(this, "paused", &[Flag(false)])
    }

    fn seek(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let time = Value::arg(args, 0);
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        u.send(
            this,
            "totalTime",
            &[Number(u.number(time)), suppress_events],
        )
    }

    fn restart(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let include_delay = Flag(u.truth(args.first().copied().unwrap_or(Flag(false))));
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        u.send(this, "reversed", &[Flag(false)])?;
        u.send(this, "paused", &[Flag(false)])?;
        u.send(
            this,
            "totalTime",
            &[
                if u.truth(include_delay) {
                    Number(-(u.number(u.get(this, "_delay")?)))
                } else {
                    Number(0.0)
                },
                suppress_events,
                Flag(true),
            ],
        )
    }

    fn reverse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let from = args.first().copied().unwrap_or(Null);
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        if u.truth(u.get(u.list(args), "length")?) {
            u.send(
                this,
                "seek",
                &[
                    {
                        let test = from;
                        if u.truth(test) {
                            test
                        } else {
                            u.send(this, "totalDuration", &[])?
                        }
                    },
                    suppress_events,
                ],
            )?;
        }
        u.send(this, "reversed", &[Flag(true)])?;
        u.send(this, "paused", &[Flag(false)])
    }

    fn render(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn invalidate(_: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(this)
    }

    fn is_active(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut raw_time = Number(f64::NAN);
        let tl = u.get(this, "_timeline")?;
        Ok(Flag(u.truth({
            let test = Flag(tl.missing());
            if u.truth(test) {
                test
            } else {
                {
                    let test = {
                        let test = {
                            let test = {
                                let test = Flag(!(u.truth(u.get(this, "_gc")?)));
                                if !u.truth(test) {
                                    test
                                } else {
                                    Flag(!(u.truth(u.get(this, "_paused")?)))
                                }
                            };
                            if !u.truth(test) {
                                test
                            } else {
                                u.send(tl, "isActive", &[])?
                            }
                        };
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.compare(
                                {
                                    raw_time = Number(u.number(u.send(tl, "rawTime", &[])?));
                                    raw_time
                                },
                                u.get(this, "_startTime")?,
                                Comparison::GreaterEqual,
                            ))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            raw_time,
                            u.plus(
                                u.get(this, "_startTime")?,
                                Number(
                                    (u.number(u.send(this, "totalDuration", &[])?))
                                        / (u.number(u.get(this, "_timeScale")?)),
                                ),
                            ),
                            Comparison::Less,
                        ))
                    }
                }
            }
        })))
    }

    fn _enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let enabled = Flag(u.truth(Value::arg(args, 0)));
        let ignore_timeline = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        u.set(this, "_gc", Flag(!(u.truth(enabled))))?;
        u.set(
            this,
            "_active",
            Flag(u.truth({
                let test = {
                    let test = {
                        let test = enabled;
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(!(u.truth(u.get(this, "_paused")?)))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            u.get(this, "_totalTime")?,
                            Number(0.0),
                            Comparison::Greater,
                        ))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.get(this, "_totalTime")?,
                        u.get(this, "_totalDuration")?,
                        Comparison::Less,
                    ))
                }
            })),
        )?;
        if !(u.truth(ignore_timeline)) {
            if (u.truth(enabled)) && (u.get(this, "timeline")?.missing()) {
                u.send(
                    u.get(this, "_timeline")?,
                    "add",
                    &[
                        this,
                        Number(
                            (u.number(u.get(this, "_startTime")?))
                                - (u.number(u.get(this, "_delay")?)),
                        ),
                    ],
                )?;
            } else if (!(u.truth(enabled))) && (!u.get(this, "timeline")?.missing()) {
                u.send(u.get(this, "_timeline")?, "_remove", &[this, Flag(true)])?;
            }
        }
        Ok(Flag(false))
    }

    fn _kill(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.send(
            this,
            "_enabled",
            &[Flag(false), Flag(false)],
        )?)))
    }

    fn kill(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vars = args.first().copied().unwrap_or(Null);
        let target = args.get(1).copied().unwrap_or(Null);
        u.send(this, "_kill", &[vars, target])?;
        Ok(this)
    }

    fn _uncache(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let include_self = Flag(u.truth(Value::arg(args, 0)));

        let mut tween = if u.truth(include_self) {
            this
        } else {
            u.get(this, "timeline")?
        };

        while u.truth(tween) {
            u.iteration()?;
            u.set(tween, "_dirty", Flag(true))?;
            tween = u.get(tween, "timeline")?;
        }
        Ok(this)
    }

    fn _swap_self_in_params(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let params = Value::arg(args, 0);

        let mut i = Number(f64::from(u.int(u.get(params, "length")?)));
        let copy = u.send(params, "concat", &[])?;

        while u.compare(
            {
                i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                i
            },
            Number(-1.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            if u.at(params, i)? == u.text("{self}") {
                u.put(copy, i, this)?;
            }
        }
        Ok(copy)
    }

    fn event_callback(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let callback = args.get(1).copied().unwrap_or(Null);
        let params = args.get(2).copied().unwrap_or(Null);
        if type_.missing() {
            return Ok(Null);
        }
        if u.equals(
            u.send(type_, "substr", &[Number(0.0), Number(2.0)])?,
            u.text("on"),
        ) {
            if u.equals(u.get(u.list(args), "length")?, Number(1.0)) {
                return u.at(u.get(this, "vars")?, type_);
            }
            if callback.missing() {
                u.remove(u.get(this, "vars")?, type_)?;
            } else {
                u.put(u.get(this, "vars")?, type_, callback)?;
                u.put(
                    u.get(this, "vars")?,
                    u.plus(type_, u.text("Params")),
                    if (u.is(params, u.class("Array")?))
                        && (u.send(
                            u.send(params, "join", &[u.text("")])?,
                            "indexOf",
                            &[u.text("{self}")],
                        )? != Number(-1.0))
                    {
                        u.send(this, "_swapSelfInParams", &[params])?
                    } else {
                        params
                    },
                )?;
            }
            if u.equals(type_, u.text("onUpdate")) {
                u.set(this, "_onUpdate", callback)?;
            }
        }
        Ok(this)
    }

    fn delay(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        if !(u.truth(u.get(u.list(args), "length")?)) {
            return u.get(this, "_delay");
        }
        if u.truth(u.path(this, &["_timeline", "smoothChildTiming"])?) {
            u.send(
                this,
                "startTime",
                &[Number(
                    (u.number(u.plus(u.get(this, "_startTime")?, value)))
                        - (u.number(u.get(this, "_delay")?)),
                )],
            )?;
        }
        u.set(this, "_delay", value)?;
        Ok(this)
    }

    fn duration(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        if !(u.truth(u.get(u.list(args), "length")?)) {
            u.set(this, "_dirty", Flag(false))?;
            return u.get(this, "_duration");
        }
        u.set(this, "_duration", u.set(this, "_totalDuration", value)?)?;
        u.send(this, "_uncache", &[Flag(true)])?;
        if u.truth(u.path(this, &["_timeline", "smoothChildTiming"])?)
            && u.compare(u.get(this, "_time")?, Number(0.0), Comparison::Greater)
            && u.compare(
                u.get(this, "_time")?,
                u.get(this, "_duration")?,
                Comparison::Less,
            )
            && !u.equals(value, Number(0.0))
        {
            u.send(
                this,
                "totalTime",
                &[
                    Number(
                        (u.number(u.get(this, "_totalTime")?))
                            * ((u.number(value)) / (u.number(u.get(this, "_duration")?))),
                    ),
                    Flag(true),
                ],
            )?;
        }
        Ok(this)
    }

    fn total_duration(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        u.set(this, "_dirty", Flag(false))?;
        Ok(if !(u.truth(u.get(u.list(args), "length")?)) {
            u.get(this, "_totalDuration")?
        } else {
            u.send(this, "duration", &[value])?
        })
    }

    fn time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        if !(u.truth(u.get(u.list(args), "length")?)) {
            return u.get(this, "_time");
        }
        if u.truth(u.get(this, "_dirty")?) {
            u.send(this, "totalDuration", &[])?;
        }
        if u.compare(value, u.get(this, "_duration")?, Comparison::Greater) {
            value = Number(u.number(u.get(this, "_duration")?));
        }
        u.send(this, "totalTime", &[value, suppress_events])
    }

    fn total_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut time = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let uncapped = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let mut tl: Value;
        if !(u.truth(u.get(u.list(args), "length")?)) {
            return u.get(this, "_totalTime");
        }
        if u.truth(u.get(this, "_timeline")?) {
            if (u.compare(time, Number(0.0), Comparison::Less)) && (!(u.truth(uncapped))) {
                time = Number(u.number(u.plus(time, u.send(this, "totalDuration", &[])?)));
            }
            if u.truth(u.path(this, &["_timeline", "smoothChildTiming"])?) {
                if u.truth(u.get(this, "_dirty")?) {
                    u.send(this, "totalDuration", &[])?;
                }
                if (u.compare(time, u.get(this, "_totalDuration")?, Comparison::Greater))
                    && (!(u.truth(uncapped)))
                {
                    time = Number(u.number(u.get(this, "_totalDuration")?));
                }
                tl = u.get(this, "_timeline")?;
                u.set(
                    this,
                    "_startTime",
                    Number(
                        (u.number(if u.truth(u.get(this, "_paused")?) {
                            u.get(this, "_pauseTime")?
                        } else {
                            u.get(tl, "_time")?
                        })) - ((u.number(if !(u.truth(u.get(this, "_reversed")?)) {
                            time
                        } else {
                            Number((u.number(u.get(this, "_totalDuration")?)) - (u.number(time)))
                        })) / (u.number(u.get(this, "_timeScale")?))),
                    ),
                )?;
                if !(u.truth(u.path(this, &["_timeline", "_dirty"])?)) {
                    u.send(this, "_uncache", &[Flag(false)])?;
                }
                if !u.get(tl, "_timeline")?.missing() {
                    while u.truth(u.get(tl, "_timeline")?) {
                        u.iteration()?;
                        if u.path(tl, &["_timeline", "_time"])?
                            != Number(
                                (u.number(
                                    u.plus(u.get(tl, "_startTime")?, u.get(tl, "_totalTime")?),
                                )) / (u.number(u.get(tl, "_timeScale")?)),
                            )
                        {
                            u.send(tl, "totalTime", &[u.get(tl, "_totalTime")?, Flag(true)])?;
                        }
                        tl = u.get(tl, "_timeline")?;
                    }
                }
            }
            if u.truth(u.get(this, "_gc")?) {
                u.send(this, "_enabled", &[Flag(true), Flag(false)])?;
            }
            if (!u.equals(u.get(this, "_totalTime")?, time))
                || (u.get(this, "_duration")? == Number(0.0))
            {
                u.send(this, "render", &[time, suppress_events, Flag(false)])?;
            }
        }
        Ok(this)
    }

    fn progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        Ok(if !(u.truth(u.get(u.list(args), "length")?)) {
            Number((u.number(u.get(this, "_time")?)) / (u.number(u.send(this, "duration", &[])?)))
        } else {
            u.send(
                this,
                "totalTime",
                &[
                    Number((u.number(u.send(this, "duration", &[])?)) * (u.number(value))),
                    suppress_events,
                ],
            )?
        })
    }

    fn total_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        Ok(if !(u.truth(u.get(u.list(args), "length")?)) {
            Number((u.number(u.get(this, "_time")?)) / (u.number(u.send(this, "duration", &[])?)))
        } else {
            u.send(
                this,
                "totalTime",
                &[
                    Number((u.number(u.send(this, "duration", &[])?)) * (u.number(value))),
                    suppress_events,
                ],
            )?
        })
    }

    fn start_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        if !(u.truth(u.get(u.list(args), "length")?)) {
            return u.get(this, "_startTime");
        }
        if !u.equals(value, u.get(this, "_startTime")?) {
            u.set(this, "_startTime", value)?;
            if u.truth(u.get(this, "timeline")?)
                && u.truth(u.path(this, &["timeline", "_sortChildren"])?)
            {
                u.send(
                    u.get(this, "timeline")?,
                    "add",
                    &[
                        this,
                        Number((u.number(value)) - (u.number(u.get(this, "_delay")?))),
                    ],
                )?;
            }
        }
        Ok(this)
    }

    fn time_scale(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(args.first().copied().unwrap_or(Number(f64::NAN))));
        let t: Value;
        if !(u.truth(u.get(u.list(args), "length")?)) {
            return u.get(this, "_timeScale");
        }
        value = Number(u.number({
            let test = value;
            if u.truth(test) {
                test
            } else {
                Number(0.000001)
            }
        }));
        if (u.truth(u.get(this, "_timeline")?))
            && (u.truth(u.path(this, &["_timeline", "smoothChildTiming"])?))
        {
            t = Number(u.number(
                if (u.truth(u.get(this, "_pauseTime")?))
                    || (u.equals(u.get(this, "_pauseTime")?, Number(0.0)))
                {
                    u.get(this, "_pauseTime")?
                } else {
                    u.path(this, &["_timeline", "_totalTime"])?
                },
            ));
            u.set(
                this,
                "_startTime",
                Number(
                    (u.number(t))
                        - ((((u.number(t)) - (u.number(u.get(this, "_startTime")?)))
                            * (u.number(u.get(this, "_timeScale")?)))
                            / (u.number(value))),
                ),
            )?;
        }
        u.set(this, "_timeScale", value)?;
        u.send(this, "_uncache", &[Flag(false)])
    }

    fn reversed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(args.first().copied().unwrap_or(Flag(false))));
        if !(u.truth(u.get(u.list(args), "length")?)) {
            return u.get(this, "_reversed");
        }
        if !u.equals(value, u.get(this, "_reversed")?) {
            u.set(this, "_reversed", value)?;
            u.send(
                this,
                "totalTime",
                &[
                    if (u.truth(u.get(this, "_timeline")?))
                        && (!(u.truth(u.path(this, &["_timeline", "smoothChildTiming"])?)))
                    {
                        Number(
                            (u.number(u.send(this, "totalDuration", &[])?))
                                - (u.number(u.get(this, "_totalTime")?)),
                        )
                    } else {
                        u.get(this, "_totalTime")?
                    },
                    Flag(true),
                ],
            )?;
        }
        Ok(this)
    }

    fn paused(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(args.first().copied().unwrap_or(Flag(false))));
        let raw: Value;
        let elapsed: Value;
        if !(u.truth(u.get(u.list(args), "length")?)) {
            return u.get(this, "_paused");
        }
        if !u.equals(value, u.get(this, "_paused")?) && u.truth(u.get(this, "_timeline")?) {
            raw = Number(u.number(u.send(u.get(this, "_timeline")?, "rawTime", &[])?));
            elapsed = Number((u.number(raw)) - (u.number(u.get(this, "_pauseTime")?)));
            if (!(u.truth(value))) && (u.truth(u.path(this, &["_timeline", "smoothChildTiming"])?))
            {
                u.set(
                    this,
                    "_startTime",
                    u.plus(u.get(this, "_startTime")?, elapsed),
                )?;
                u.send(this, "_uncache", &[Flag(false)])?;
            }
            u.set(
                this,
                "_pauseTime",
                if u.truth(value) {
                    raw
                } else {
                    Number(f64::NAN)
                },
            )?;
            u.set(this, "_paused", value)?;
            u.set(this, "_active", {
                let test = {
                    let test = Flag(!(u.truth(value)));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            u.get(this, "_totalTime")?,
                            Number(0.0),
                            Comparison::Greater,
                        ))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        u.get(this, "_totalTime")?,
                        u.get(this, "_totalDuration")?,
                        Comparison::Less,
                    ))
                }
            })?;
            if (((!(u.truth(value))) && (!u.equals(elapsed, Number(0.0))))
                && (u.truth(u.get(this, "_initted")?)))
                && (u.send(this, "duration", &[])? != Number(0.0))
            {
                u.send(
                    this,
                    "render",
                    &[
                        if u.truth(u.path(this, &["_timeline", "smoothChildTiming"])?) {
                            u.get(this, "_totalTime")?
                        } else {
                            Number(
                                ((u.number(raw)) - (u.number(u.get(this, "_startTime")?)))
                                    / (u.number(u.get(this, "_timeScale")?)),
                            )
                        },
                        Flag(true),
                        Flag(true),
                    ],
                )?;
            }
        }
        if (u.truth(u.get(this, "_gc")?)) && (!(u.truth(value))) {
            u.send(this, "_enabled", &[Flag(true), Flag(false)])?;
        }
        Ok(this)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "version", u.text("12.1.1"))?;
        u.set(this, "ticker", u.construct(u.class("Shape")?, &[])?)?;
        u.set(this, "_rootFrame", Number(-1.0))?;
        u.set(
            this,
            "_tickEvent",
            u.construct(u.class("Event")?, &[u.text("tick")])?,
        )?;
        u.set(this, "_tinyNum", Number(1e-10))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let duration = Number(u.number(args.first().copied().unwrap_or(Number(0.0))));
        let vars_value = args.get(1).copied().unwrap_or(Null);

        u.base_init(this, "Object", &[])?;
        u.set(this, "vars", {
            let test = vars_value;
            if u.truth(test) { test } else { u.record(&[]) }
        })?;
        if u.truth(u.path(this, &["vars", "_isGSVars"])?) {
            u.set(this, "vars", u.path(this, &["vars", "vars"])?)?;
        }
        u.set(
            this,
            "_duration",
            u.set(this, "_totalDuration", {
                let test = duration;
                if u.truth(test) { test } else { Number(0.0) }
            })?,
        )?;
        u.set(this, "_delay", {
            let test = Number(u.number(u.path(this, &["vars", "delay"])?));
            if u.truth(test) { test } else { Number(0.0) }
        })?;
        u.set(this, "_timeScale", Number(1.0))?;
        u.set(this, "_totalTime", u.set(this, "_time", Number(0.0))?)?;
        u.set(this, "data", u.path(this, &["vars", "data"])?)?;
        u.set(this, "_rawPrevTime", Number(-1.0))?;
        if u.get(u.class("com.greensock.core.Animation")?, "_rootTimeline")?
            .missing()
        {
            if u.equals(
                u.get(u.class("com.greensock.core.Animation")?, "_rootFrame")?,
                Number(-1.0),
            ) {
                u.set(
                    u.class("com.greensock.core.Animation")?,
                    "_rootFrame",
                    Number(0.0),
                )?;
                u.set(
                    u.class("com.greensock.core.Animation")?,
                    "_rootFramesTimeline",
                    u.construct(u.class("com.greensock.core.SimpleTimeline")?, &[])?,
                )?;
                u.set(
                    u.class("com.greensock.core.Animation")?,
                    "_rootTimeline",
                    u.construct(u.class("com.greensock.core.SimpleTimeline")?, &[])?,
                )?;
                u.set(
                    u.get(u.class("com.greensock.core.Animation")?, "_rootTimeline")?,
                    "_startTime",
                    Number((u.number(u.builtin(Builtin::Time, &[])?)) / (1000.0)),
                )?;
                u.set(
                    u.get(
                        u.class("com.greensock.core.Animation")?,
                        "_rootFramesTimeline",
                    )?,
                    "_startTime",
                    Number(0.0),
                )?;
                u.set(
                    u.get(u.class("com.greensock.core.Animation")?, "_rootTimeline")?,
                    "_active",
                    u.set(
                        u.get(
                            u.class("com.greensock.core.Animation")?,
                            "_rootFramesTimeline",
                        )?,
                        "_active",
                        Flag(true),
                    )?,
                )?;
                u.send(
                    u.get(u.class("com.greensock.core.Animation")?, "ticker")?,
                    "addEventListener",
                    &[
                        u.text("enterFrame"),
                        u.get(u.class("com.greensock.core.Animation")?, "_updateRoot")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            } else {
                return Ok(Undefined);
            }
        }
        let tl = if u.truth(u.path(this, &["vars", "useFrames"])?) {
            u.get(
                u.class("com.greensock.core.Animation")?,
                "_rootFramesTimeline",
            )?
        } else {
            u.get(u.class("com.greensock.core.Animation")?, "_rootTimeline")?
        };
        u.send(tl, "add", &[this, u.get(tl, "_time")?])?;
        u.set(
            this,
            "_reversed",
            Flag(u.equals(u.path(this, &["vars", "reversed"])?, Flag(true))),
        )?;
        if u.truth(u.path(this, &["vars", "paused"])?) {
            u.send(this, "paused", &[Flag(true)])?;
        }
        Ok(Undefined)
    }
}

pub mod prop_tween {
    use super::*;
    pub const PROP_TWEEN: Panel = Panel {
        name: "com.greensock.core.PropTween",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("t", Kind::Reference),
            Field("p", Kind::String),
            Field("s", Kind::Number),
            Field("c", Kind::Number),
            Field("f", Kind::Boolean),
            Field("pr", Kind::Int),
            Field("pg", Kind::Boolean),
            Field("n", Kind::String),
            Field("r", Kind::Boolean),
            Field("_next", Kind::Reference),
            Field("_prev", Kind::Reference),
        ],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        let property = u.coerce(Value::arg(args, 1), Kind::String);
        let start = Number(u.number(Value::arg(args, 2)));
        let change = Number(u.number(Value::arg(args, 3)));
        let name = u.coerce(Value::arg(args, 4), Kind::String);
        let is_plugin = Flag(u.truth(Value::arg(args, 5)));
        let next = args.get(6).copied().unwrap_or(Null);
        let priority = Number(f64::from(
            u.int(args.get(7).copied().unwrap_or(Number(0.0))),
        ));
        u.base_init(this, "Object", &[])?;
        u.set(this, "t", target)?;
        u.set(this, "p", property)?;
        u.set(this, "s", start)?;
        u.set(this, "c", change)?;
        u.set(this, "n", name)?;
        u.set(
            this,
            "f",
            Flag(u.is(u.at(target, property)?, u.class("Function")?)),
        )?;
        u.set(this, "pg", is_plugin)?;
        if u.truth(next) {
            u.set(next, "_prev", this)?;
            u.set(this, "_next", next)?;
        }
        u.set(this, "pr", priority)?;
        Ok(Undefined)
    }
}

pub mod simple_timeline {
    use super::*;
    pub const SIMPLE_TIMELINE: Panel = Panel {
        name: "com.greensock.core.SimpleTimeline",
        base: "com.greensock.core.Animation",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("autoRemoveChildren", Kind::Boolean),
            Field("smoothChildTiming", Kind::Boolean),
            Field("_sortChildren", Kind::Boolean),
            Field("_first", Kind::Reference),
            Field("_last", Kind::Reference),
            Method("insert", insert),
            Method("add", add),
            Method("_remove", _remove),
            Method("render", render),
            Method("rawTime", raw_time),
        ],
        start: None,
        create: Some(build),
    };

    fn insert(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let child = Value::arg(args, 0);
        let position = args.get(1).copied().unwrap_or(Number(0.0));
        u.send(
            this,
            "add",
            &[child, {
                let test = position;
                if u.truth(test) { test } else { Number(0.0) }
            }],
        )
    }

    fn add(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let child = Value::arg(args, 0);
        let position = args.get(1).copied().unwrap_or(u.text("+=0"));

        let st: Value;
        u.set(
            child,
            "_startTime",
            u.plus(
                Number(u.number({
                    let test = position;
                    if u.truth(test) { test } else { Number(0.0) }
                })),
                u.get(child, "_delay")?,
            ),
        )?;
        if u.truth(u.get(child, "_paused")?) && !u.equals(this, u.get(child, "_timeline")?) {
            u.set(
                child,
                "_pauseTime",
                u.plus(
                    u.get(child, "_startTime")?,
                    Number(
                        ((u.number(u.send(this, "rawTime", &[])?))
                            - (u.number(u.get(child, "_startTime")?)))
                            / (u.number(u.get(child, "_timeScale")?)),
                    ),
                ),
            )?;
        }
        if u.truth(u.get(child, "timeline")?) {
            u.send(u.get(child, "timeline")?, "_remove", &[child, Flag(true)])?;
        }
        u.set(child, "timeline", u.set(child, "_timeline", this)?)?;
        if u.truth(u.get(child, "_gc")?) {
            u.send(child, "_enabled", &[Flag(true), Flag(true)])?;
        }
        let mut prev_tween = u.get(this, "_last")?;
        if u.truth(u.get(this, "_sortChildren")?) {
            st = Number(u.number(u.get(child, "_startTime")?));

            while (u.truth(prev_tween))
                && (u.compare(u.get(prev_tween, "_startTime")?, st, Comparison::Greater))
            {
                u.iteration()?;
                prev_tween = u.get(prev_tween, "_prev")?;
            }
        }
        if u.truth(prev_tween) {
            u.set(child, "_next", u.get(prev_tween, "_next")?)?;
            u.set(prev_tween, "_next", u.send(this, "Animation", &[child])?)?;
        } else {
            u.set(child, "_next", u.get(this, "_first")?)?;
            u.set(this, "_first", u.send(this, "Animation", &[child])?)?;
        }
        if u.truth(u.get(child, "_next")?) {
            u.set(u.get(child, "_next")?, "_prev", child)?;
        } else {
            u.set(this, "_last", u.send(this, "Animation", &[child])?)?;
        }
        u.set(child, "_prev", prev_tween)?;
        if u.truth(u.get(this, "_timeline")?) {
            u.send(this, "_uncache", &[Flag(true)])?;
        }
        Ok(this)
    }

    fn _remove(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tween = Value::arg(args, 0);
        let skip_disable = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        if u.equals(u.get(tween, "timeline")?, this) {
            if !(u.truth(skip_disable)) {
                u.send(tween, "_enabled", &[Flag(false), Flag(true)])?;
            }
            u.set(tween, "timeline", Null)?;
            if u.truth(u.get(tween, "_prev")?) {
                u.set(u.get(tween, "_prev")?, "_next", u.get(tween, "_next")?)?;
            } else if u.get(this, "_first")? == tween {
                u.set(this, "_first", u.get(tween, "_next")?)?;
            }
            if u.truth(u.get(tween, "_next")?) {
                u.set(u.get(tween, "_next")?, "_prev", u.get(tween, "_prev")?)?;
            } else if u.get(this, "_last")? == tween {
                u.set(this, "_last", u.get(tween, "_prev")?)?;
            }
            if u.truth(u.get(this, "_timeline")?) {
                u.send(this, "_uncache", &[Flag(true)])?;
            }
        }
        Ok(this)
    }

    fn render(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let time = Number(u.number(Value::arg(args, 0)));
        let suppress_events = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let force = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));

        let mut next: Value;
        let mut tween = u.get(this, "_first")?;
        u.set(
            this,
            "_totalTime",
            u.set(this, "_time", u.set(this, "_rawPrevTime", time)?)?,
        )?;

        while u.truth(tween) {
            u.iteration()?;
            next = u.get(tween, "_next")?;
            if (u.truth(u.get(tween, "_active")?))
                || ((u.compare(time, u.get(tween, "_startTime")?, Comparison::GreaterEqual))
                    && (!(u.truth(u.get(tween, "_paused")?))))
            {
                if !(u.truth(u.get(tween, "_reversed")?)) {
                    u.send(
                        tween,
                        "render",
                        &[
                            Number(
                                ((u.number(time)) - (u.number(u.get(tween, "_startTime")?)))
                                    * (u.number(u.get(tween, "_timeScale")?)),
                            ),
                            suppress_events,
                            force,
                        ],
                    )?;
                } else {
                    u.send(
                        tween,
                        "render",
                        &[
                            Number(
                                (u.number(if !(u.truth(u.get(tween, "_dirty")?)) {
                                    u.get(tween, "_totalDuration")?
                                } else {
                                    u.send(tween, "totalDuration", &[])?
                                })) - (((u.number(time))
                                    - (u.number(u.get(tween, "_startTime")?)))
                                    * (u.number(u.get(tween, "_timeScale")?))),
                            ),
                            suppress_events,
                            force,
                        ],
                    )?;
                }
            }
            tween = next;
        }
        Ok(Undefined)
    }

    fn raw_time(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_totalTime")?)))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let vars = args.first().copied().unwrap_or(Null);
        u.base_init(this, "com.greensock.core.Animation", &[Number(0.0), vars])?;
        u.set(
            this,
            "autoRemoveChildren",
            u.set(this, "smoothChildTiming", Flag(true))?,
        )?;
        Ok(Undefined)
    }
}
