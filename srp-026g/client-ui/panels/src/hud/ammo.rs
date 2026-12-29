use super::*;

pub mod ammo_indicator {
    use super::*;
    pub const AMMO_INDICATOR: Panel = Panel {
        name: "survarium.ammo.AmmoIndicator",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[Method("sameAmmo", same_ammo)],
        instance: &[
            Field("ammoAmmount", Kind::Reference),
            Field("clipAmmount", Kind::Reference),
            Field("clipAmmount2", Kind::Reference),
            Field("primIndicator", Kind::Reference),
            Field("setIndicator", Kind::Reference),
            Field("secIndicator", Kind::Reference),
            Field("cQueueSize", Kind::Reference),
            Field("statminaProgress", Kind::Reference),
            Field("SELECTED_AMMO_FRAME", Kind::Uint),
            Field("DEFAULLT_AMMO_FRAME", Kind::Uint),
            Field("SELECTED_ALPHA", Kind::Uint),
            Field("DEFAULLT_ALPHA", Kind::Number),
            Field("RENDERER_WIDTH", Kind::Int),
            Field("_ammoAmmount", Kind::Reference),
            Field("_currentAmmo", Kind::Uint),
            Field("_activeAmmo", Kind::Int),
            Field("_totalList", Kind::Reference),
            Field("_ammolist", Kind::Reference),
            Field("_clip", Kind::Uint),
            Field("_selectedAmmo", Kind::Int),
            Field("renderers", Kind::Reference),
            Field("_shownClip", Kind::Reference),
            Method("setAmmoClip", set_ammo_clip),
            Method("setAmmo", set_ammo),
            Method("setSelectedAmmo", set_selected_ammo),
            Method("setActiveAmmo", set_active_ammo),
            Method("setQueueSize", set_queue_size),
            Method("updateAmmoIndicator", update_ammo_indicator),
            Method("updatePos", update_pos),
            Method("draw", draw),
        ],
        start: None,
        create: Some(build),
    };

    fn set_ammo_clip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let amount = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if !(u.truth(u.get(this, "_totalList")?)) {
            return Ok(Undefined);
        }
        u.set(this, "_clip", amount)?;
        let mut str = u.text("");
        let selected = u.at(u.get(this, "_totalList")?, u.get(this, "_selectedAmmo")?)?;
        let rounds = Number(f64::from(u.int(if u.truth(selected) {
            amount
        } else {
            Number(0.0)
        }) as u32));
        let count = Number(f64::from(u.int(if u.truth(selected) {
            Number(f64::from(u.int(u.get(selected, "count")?)))
        } else {
            Number(0.0)
        })));
        if ((u.truth(u.get(this, "_shownClip")?))
            && (u.equals(u.path(this, &["_shownClip", "rounds"])?, rounds)))
            && (u.equals(u.path(this, &["_shownClip", "count"])?, count))
        {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_shownClip",
            u.record(&[("rounds", rounds), ("count", count)]),
        )?;
        u.set(
            u.get(this, "ammoAmmount")?,
            "text",
            u.send(rounds, "toString", &[])?,
        )?;
        if u.equals(count, Number(0.0)) {
            str = u.text("000");
        } else if u.compare(count, Number(10.0), Comparison::Less) {
            str = u.text("00");
        } else if (u.compare(count, Number(9.0), Comparison::Greater))
            && (u.compare(count, Number(100.0), Comparison::Less))
        {
            str = u.text("0");
        }
        u.set(u.get(this, "clipAmmount2")?, "text", str)?;
        u.set(
            u.get(this, "clipAmmount")?,
            "text",
            if u.truth(count) {
                u.send(count, "toString", &[])?
            } else {
                u.text("")
            },
        )?;
        u.set(
            u.get(this, "clipAmmount")?,
            "width",
            u.plus(u.path(this, &["clipAmmount", "textWidth"])?, Number(3.0)),
        )?;
        u.set(
            u.get(this, "clipAmmount")?,
            "x",
            u.plus(
                u.path(this, &["clipAmmount2", "x"])?,
                u.path(this, &["clipAmmount2", "textWidth"])?,
            ),
        )?;
        Ok(Undefined)
    }

    fn set_ammo(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let same = Flag(u.truth(u.send(
            u.class("survarium.ammo.AmmoIndicator")?,
            "sameAmmo",
            &[u.get(this, "_totalList")?, value],
        )?));
        u.set(this, "_totalList", value)?;
        if u.truth(same) {
            u.send(this, "updatePos", &[])?;
        } else {
            u.send(this, "invalidateData", &[])?;
        }
        Ok(Undefined)
    }

    fn same_ammo(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let a = Value::arg(args, 0);
        let b = Value::arg(args, 1);

        if ((a.missing()) || (b.missing())) || (!u.equals(u.get(a, "length")?, u.get(b, "length")?))
        {
            return Ok(Flag(false));
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(a, "length")?, Comparison::Less) {
            u.iteration()?;
            if ((!u.equals(u.get(u.at(a, i)?, "name")?, u.get(u.at(b, i)?, "name")?))
                || (!u.equals(u.get(u.at(a, i)?, "count")?, u.get(u.at(b, i)?, "count")?)))
                || (!u.equals(u.get(u.at(a, i)?, "icon")?, u.get(u.at(b, i)?, "icon")?))
            {
                return Ok(Flag(false));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Flag(true))
    }

    fn set_selected_ammo(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if u.equals(
            Number(f64::from(u.int(value))),
            u.get(this, "_selectedAmmo")?,
        ) {
            return Ok(Undefined);
        }
        u.set(this, "_selectedAmmo", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn set_active_ammo(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let uid = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if u.equals(Number(f64::from(u.int(uid))), u.get(this, "_activeAmmo")?) {
            return Ok(Undefined);
        }
        u.set(this, "_activeAmmo", uid)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn set_queue_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let uid = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if !(u.truth(u.get(this, "_totalList")?)) {
            return Ok(Undefined);
        }
        if !u.equals(u.path(this, &["cQueueSize", "currentFrame"])?, uid) {
            u.send(u.get(this, "cQueueSize")?, "gotoAndStop", &[uid])?;
        }
        Ok(Undefined)
    }

    fn update_ammo_indicator(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut res_ammo: Value;

        let mut label: Value;
        let mut res_final_width: Value;
        let mut is_new: Value;
        if !(u.truth(u.get(this, "_totalList")?)) {
            return Ok(Undefined);
        }
        let mut i = Number(f64::from(u.int(u.path(this, &["_totalList", "length"])?)));
        while u.compare(i, u.path(this, &["_ammolist", "length"])?, Comparison::Less) {
            u.iteration()?;
            res_ammo = u.at(u.get(this, "_ammolist")?, i)?;
            if u.truth(res_ammo) {
                u.send(this, "removeChild", &[res_ammo])?;
            }
            if u.truth(res_ammo) {
                u.send(
                    res_ammo,
                    "removeEventListener",
                    &[
                        u.get(u.class("Event")?, "RESIZE")?,
                        u.get(this, "updatePos")?,
                    ],
                )?;
            }
            u.send(u.get(this, "_ammolist")?, "splice", &[i, Number(1.0)])?;
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(this, "renderers", u.list(&[]))?;

        let mut max_size = Number(0.0);
        i = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["_totalList", "length"])?)) - (1.0),
        ))));
        while u.compare(i, Number(0.0), Comparison::GreaterEqual) {
            u.iteration()?;
            if !(u.truth(u.at(u.get(this, "_ammolist")?, i)?)) {
                res_ammo = u.construct(u.class("ResAmmo")?, &[])?;
                u.put(u.get(this, "_ammolist")?, i, res_ammo)?;
                u.send(this, "addChild", &[res_ammo])?;
                u.send(
                    res_ammo,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "RESIZE")?,
                        u.get(this, "updatePos")?,
                    ],
                )?;
            } else {
                res_ammo = u.at(u.get(this, "_ammolist")?, i)?;
            }
            label = u.coerce(
                if !u
                    .get(u.at(u.get(this, "_totalList")?, i)?, "name")?
                    .missing()
                {
                    u.get(u.at(u.get(this, "_totalList")?, i)?, "name")?
                } else {
                    u.text("null")
                },
                Kind::String,
            );
            if u.equals(u.get(this, "_selectedAmmo")?, i) {
                u.send(u.get(this, "renderers")?, "push", &[res_ammo])?;
                is_new = Flag(!u.equals(u.get(res_ammo, "label")?, label));
                if u.truth(is_new) {
                    u.set(res_ammo, "label", label)?;
                }
                if (!u.equals(u.get(res_ammo, "state")?, Number(1.0))) || (u.truth(is_new)) {
                    u.send(res_ammo, "playIn", &[])?;
                }
            } else {
                u.send(u.get(this, "renderers")?, "push", &[res_ammo])?;
                if !u.equals(u.get(res_ammo, "label")?, label) {
                    u.set(res_ammo, "label", label)?;
                }
                if !u.equals(u.get(res_ammo, "state")?, Number(0.0)) {
                    u.send(res_ammo, "playOut", &[])?;
                }
            }
            if !u.equals(
                u.path(res_ammo, &["ammoTypeIcon", "currentFrame"])?,
                u.plus(
                    u.get(u.at(u.get(this, "_totalList")?, i)?, "icon")?,
                    Number(1.0),
                ),
            ) {
                u.send(
                    u.get(res_ammo, "ammoTypeIcon")?,
                    "gotoAndStop",
                    &[u.plus(
                        u.get(u.at(u.get(this, "_totalList")?, i)?, "icon")?,
                        Number(1.0),
                    )],
                )?;
            }
            u.set(res_ammo, "y", u.path(this, &["cQueueSize", "y"])?)?;
            res_final_width = Number(f64::from(u.int(u.send(res_ammo, "getFinalWidth", &[])?)));
            if u.compare(max_size, res_final_width, Comparison::Less) {
                max_size = Number(f64::from(u.int(res_final_width)));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        u.set(
            u.get(this, "cQueueSize")?,
            "x",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    Number(
                        (204.0)
                            - ((u.number(u.plus(
                                Number(
                                    (u.number(u.path(this, &["renderers", "length"])?)) * (15.0),
                                ),
                                max_size,
                            ))) - (15.0)),
                    ),
                    Number(115.0),
                ],
            )?,
        )?;
        u.send(this, "updatePos", &[])?;
        u.send(this, "setAmmoClip", &[u.get(this, "_clip")?])?;
        Ok(Undefined)
    }

    fn update_pos(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut res_x = Number(0.0);
        let mut i = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["renderers", "length"])?)) - (1.0),
        ))));
        while u.compare(i, Number(0.0), Comparison::GreaterEqual) {
            u.iteration()?;
            renderer = u.at(u.get(this, "renderers")?, i)?;
            u.set(
                renderer,
                "x",
                Number(((234.0) - (u.number(res_x))) - (u.number(u.get(renderer, "width")?))),
            )?;
            res_x = Number(f64::from(
                u.int(u.plus(res_x, u.plus(u.get(renderer, "width")?, Number(2.0)))) as u32,
            ));
            i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateAmmoIndicator", &[])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SELECTED_AMMO_FRAME", Number(2.0))?;
        u.set(this, "DEFAULLT_AMMO_FRAME", Number(1.0))?;
        u.set(this, "SELECTED_ALPHA", Number(1.0))?;
        u.set(this, "DEFAULLT_ALPHA", Number(0.7))?;
        u.set(this, "RENDERER_WIDTH", Number(22.0))?;
        u.set(this, "_activeAmmo", Number(-1.0))?;
        u.set(this, "_ammolist", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_selectedAmmo", Number(-1.0))?;
        u.set(this, "renderers", u.list(&[]))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(this, "_ammoAmmount", u.get(this, "ammoAmmount")?)?;
        u.set(u.get(this, "clipAmmount2")?, "alpha", Number(0.4))?;
        u.set(
            u.get(this, "ammoAmmount")?,
            "defaultTextFormat",
            u.send(u.get(this, "ammoAmmount")?, "getTextFormat", &[])?,
        )?;
        u.set(
            u.get(this, "clipAmmount2")?,
            "defaultTextFormat",
            u.send(u.get(this, "clipAmmount2")?, "getTextFormat", &[])?,
        )?;
        u.set(
            u.get(this, "clipAmmount")?,
            "defaultTextFormat",
            u.send(u.get(this, "clipAmmount")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }
}

pub mod ammo_renderer {
    use super::*;
    pub const AMMO_RENDERER: Panel = Panel {
        name: "survarium.ammo.AmmoRenderer",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("STATE_FULL", Kind::Uint),
            Field("STATE_THIN", Kind::Uint),
        ],
        instance: &[
            Field("textField", Kind::Reference),
            Field("background", Kind::Reference),
            Field("ammoTypeIcon", Kind::Reference),
            Field("TOTAL_FRAMES", Kind::Uint),
            Field("ANIMATION_STAGE_2_TIME", Kind::Uint),
            Field("ANIMATION_STAGE_1_TIME", Kind::Uint),
            Field("_label", Kind::String),
            Field("_tweens", Kind::Reference),
            Field("_state", Kind::Uint),
            Write("label", set_label),
            Read("label", get_label),
            Write("icon", set_icon),
            Read("icon", get_icon),
            Read("state", get_state),
            Method("playIn", play_in),
            Method("getFinalWidth", get_final_width),
            Method("playOut", play_out),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_label", value)?;
        u.set(u.get(this, "textField")?, "text", u.get(this, "_label")?)?;
        Ok(Undefined)
    }

    fn get_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_label")?, Kind::String))
    }

    fn set_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(
            u.get(this, "ammoTypeIcon")?,
            "gotoAndStop",
            &[u.plus(value, Number(1.0))],
        )
    }

    fn get_icon(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["ammoTypeIcon", "currentFrame"])?)) - (1.0),
        )) as u32)))
    }

    fn get_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_state")?) as u32)))
    }

    fn play_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let force = Flag(u.truth(args.first().copied().unwrap_or(Flag(false))));

        u.set(this, "_state", Number(1.0))?;
        let final_width = Number(f64::from(u.int(u.send(this, "getFinalWidth", &[])?) as u32));
        let frame_2 = Number(u.number(if u.truth(force) {
            Number(0.0)
        } else {
            Number((u.number(u.get(this, "ANIMATION_STAGE_2_TIME")?)) / (1000.0))
        }));
        let frame_1 = Number(u.number(if u.truth(force) {
            Number(0.0)
        } else {
            Number((u.number(u.get(this, "ANIMATION_STAGE_1_TIME")?)) / (1000.0))
        }));

        u.send(
            u.class("com.greensock.TweenLite")?,
            "killTweensOf",
            &[u.get(this, "background")?],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "killTweensOf",
            &[u.get(this, "ammoTypeIcon")?],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "killTweensOf",
            &[u.get(this, "textField")?],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "background")?,
                frame_2,
                u.record(&[("width", Number(15.0)), ("height", Number(28.0))]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "background")?,
                frame_1,
                u.record(&[
                    ("width", final_width),
                    ("height", Number(28.0)),
                    ("delay", frame_2),
                ]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "ammoTypeIcon")?,
                frame_2,
                u.record(&[
                    ("scaleX", Number(1.0)),
                    ("scaleY", Number(1.0)),
                    ("x", Number(5.0)),
                    ("y", Number(4.0)),
                ]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "ammoTypeIcon")?,
                frame_1,
                u.record(&[
                    ("scaleX", Number(1.0)),
                    ("scaleY", Number(1.0)),
                    ("x", Number((u.number(final_width)) - (18.0))),
                    ("y", Number(4.0)),
                    ("delay", frame_2),
                ]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "textField")?,
                frame_2,
                u.record(&[
                    ("width", Number(5.0)),
                    ("x", Number(5.0)),
                    ("y", Number(1.0)),
                    ("alpha", Number(0.0)),
                ]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "textField")?,
                frame_1,
                u.record(&[
                    (
                        "width",
                        u.plus(u.path(this, &["textField", "textWidth"])?, Number(5.0)),
                    ),
                    ("x", Number(10.0)),
                    ("y", Number(1.0)),
                    ("alpha", Number(1.0)),
                    ("delay", frame_2),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn get_final_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.plus(u.path(this, &["textField", "textWidth"])?, Number(37.0))) as u32,
        )))
    }

    fn play_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let force = Flag(u.truth(args.first().copied().unwrap_or(Flag(false))));

        u.set(this, "_state", Number(0.0))?;
        let frame_2 = Number(u.number(if u.truth(force) {
            Number(0.0)
        } else {
            Number((u.number(u.get(this, "ANIMATION_STAGE_2_TIME")?)) / (1000.0))
        }));
        let frame_1 = Number(u.number(if u.truth(force) {
            Number(0.0)
        } else {
            Number((u.number(u.get(this, "ANIMATION_STAGE_1_TIME")?)) / (1000.0))
        }));

        u.send(
            u.class("com.greensock.TweenLite")?,
            "killTweensOf",
            &[u.get(this, "background")?],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "killTweensOf",
            &[u.get(this, "ammoTypeIcon")?],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "killTweensOf",
            &[u.get(this, "textField")?],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "background")?,
                frame_1,
                u.record(&[("width", Number(15.0)), ("height", Number(28.0))]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "background")?,
                frame_2,
                u.record(&[
                    ("width", Number(15.0)),
                    ("height", Number(23.0)),
                    ("delay", frame_1),
                ]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "ammoTypeIcon")?,
                frame_1,
                u.record(&[
                    ("scaleX", Number(1.0)),
                    ("scaleY", Number(1.0)),
                    ("x", Number(5.0)),
                    ("y", Number(4.0)),
                ]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "ammoTypeIcon")?,
                frame_2,
                u.record(&[
                    ("scaleX", Number(0.8)),
                    ("scaleY", Number(0.8)),
                    ("x", Number(5.0)),
                    ("y", Number(3.0)),
                    ("delay", frame_1),
                ]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "textField")?,
                frame_1,
                u.record(&[
                    ("alpha", Number(0.0)),
                    ("width", Number(5.0)),
                    ("x", Number(5.0)),
                    ("y", Number(1.0)),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "STATE_FULL", Number(1.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TOTAL_FRAMES", Number(10.0))?;
        u.set(this, "ANIMATION_STAGE_2_TIME", Number(200.0))?;
        u.set(this, "ANIMATION_STAGE_1_TIME", Number(300.0))?;
        u.set(this, "_label", u.text(""))?;
        u.set(this, "_tweens", u.list(&[]))?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(u.get(this, "ammoTypeIcon")?, "gotoAndStop", &[Number(1.0)])?;
        u.set(u.get(this, "textField")?, "alpha", Number(0.0))?;
        Ok(Undefined)
    }
}
