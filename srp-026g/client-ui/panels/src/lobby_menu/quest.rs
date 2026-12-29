use super::*;

pub mod quest_list {
    use super::*;
    pub const QUEST_LIST: Panel = Panel {
        name: "survarium.quest.QuestList",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["scaleform.clik.interfaces.IDataRenderer"],
        shared: &[],
        instance: &[
            Field("list", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("overlay", Kind::Reference),
            Field("background", Kind::Reference),
            Field("border", Kind::Reference),
            Field("arrow", Kind::Reference),
            Field("_data", Kind::Reference),
            Field("_hidden", Kind::Boolean),
            Field("_rollX", Kind::Number),
            Field("_animated", Kind::Boolean),
            Method("configUI", config_ui),
            Write("enabled", set_enabled),
            Method("onLocal", on_local),
            Method("updateBordrerHint", update_bordrer_hint),
            Method("onRollOut", on_roll_out),
            Method("onRollOver", on_roll_over),
            Method("onTweenEnd", on_tween_end),
            Method("onRenderReaction", on_render_reaction),
            Write("data", set_data),
            Read("data", get_data),
            Method("draw", draw),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(u.get(this, "overlay")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "border")?, "preventAutosizing", Flag(true))?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "defaultTextFormat",
            u.send(u.get(this, "textFieldLabel")?, "getTextFormat", &[])?,
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[u.get(this, "textFieldLabel")?, u.text("quests")],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "onLocal")?, u.text("quests")],
        )?;
        u.set(u.get(this, "arrow")?, "mouseEnabled", Flag(false))?;
        u.send(
            u.get(this, "border")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onRenderReaction")?],
        )?;
        u.set(u.get(this, "arrow")?, "mouseChildren", Flag(false))?;
        u.set(u.get(this, "arrow")?, "visible", Flag(false))?;
        u.set(u.get(this, "border")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        u.set(
            this,
            "alpha",
            if u.truth(u.get(this, "enabled")?) {
                Number(1.0)
            } else {
                Number(0.7)
            },
        )?;
        u.set(this, "mouseEnabled", u.get(this, "enabled")?)?;
        u.set(this, "mouseChildren", u.get(this, "enabled")?)?;
        Ok(Undefined)
    }

    fn on_local(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "border")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.send(this, "updateBordrerHint", &[])?;
        Ok(Undefined)
    }

    fn update_bordrer_hint(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "border")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[if u.truth(u.get(this, "_hidden")?) {
                        u.text("show_quest_list")
                    } else {
                        u.text("hide_quest_list")
                    }],
                )?,
            )]),
        )?;
        Ok(Undefined)
    }

    fn on_roll_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!(u.truth(u.get(this, "_hidden")?))) || (u.truth(u.get(this, "_animated")?)) {
            return Ok(Undefined);
        }
        u.set(this, "_animated", Flag(true))?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                this,
                Number(0.2),
                u.record(&[
                    ("x", u.get(this, "_rollX")?),
                    ("onComplete", u.get(this, "onTweenEnd")?),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_roll_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!(u.truth(u.get(this, "_hidden")?))) || (u.truth(u.get(this, "_animated")?)) {
            return Ok(Undefined);
        }
        u.set(this, "_animated", Flag(true))?;
        u.set(this, "_rollX", u.get(this, "x")?)?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                this,
                Number(0.2),
                u.record(&[
                    ("x", Number((u.number(u.get(this, "_rollX")?)) - (30.0))),
                    ("onComplete", u.get(this, "onTweenEnd")?),
                ]),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_tween_end(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_animated", Flag(false))?;
        Ok(Undefined)
    }

    fn on_render_reaction(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        {
            let target_obj = u.get(this, "arrow")?;
            u.set(
                target_obj,
                "scaleX",
                Number(-(u.number(u.get(target_obj, "scaleX")?))),
            )?
        };
        u.set(this, "_hidden", Flag(!(u.truth(u.get(this, "_hidden")?))))?;
        u.send(this, "updateBordrerHint", &[])?;
        let shift = Number(f64::from(u.int(Number(
            (75.0) * (u.number(u.path(this, &["arrow", "scaleX"])?)),
        ))));
        {
            let target_obj = u.get(this, "layoutData")?;
            u.set(
                target_obj,
                "offsetH",
                Number((u.number(u.get(target_obj, "offsetH")?)) - (u.number(shift))),
            )?
        };
        u.set(this, "_animated", Flag(true))?;
        u.send(u.class("com.greensock.TweenLite")?, "killTweensOf", &[this])?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                this,
                Number(0.2),
                u.record(&[(
                    "x",
                    Number((u.number(u.get(this, "x")?)) - (u.number(shift))),
                )]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "border")?,
                Number(0.2),
                u.record(&[
                    (
                        "x",
                        if u.truth(u.get(this, "_hidden")?) {
                            Number(-7.0)
                        } else {
                            Number(-14.0)
                        },
                    ),
                    ("onComplete", u.get(this, "onTweenEnd")?),
                ]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "arrow")?,
                Number(0.2),
                u.record(&[(
                    "x",
                    if u.truth(u.get(this, "_hidden")?) {
                        Number(1.0)
                    } else {
                        Number(-6.0)
                    },
                )]),
            ],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(17.0)],
        )?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", u.cast(value, u.class("Array")?))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "draw", &[])?;
        if (u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
            && (u.truth(u.get(this, "_data")?))
        {
            u.set(
                this,
                "visible",
                Flag(u.compare(
                    u.path(this, &["_data", "length"])?,
                    Number(0.0),
                    Comparison::Greater,
                )),
            )?;
            _ = Number(f64::from(u.int(u.plus(
                Number(
                    (u.number(u.send(
                        u.class("Math")?,
                        "min",
                        &[u.path(this, &["_data", "length"])?, Number(4.0)],
                    )?)) * (u.number(u.path(this, &["list", "rowHeight"])?)),
                ),
                Number(63.0),
            ))));
            u.set(
                u.get(this, "arrow")?,
                "y",
                u.plus(
                    Number(
                        ((u.number(u.path(this, &["border", "height"])?))
                            - (u.number(u.path(this, &["arrow", "height"])?)))
                            / (2.0),
                    ),
                    Number(8.0),
                ),
            )?;
            u.set(
                u.get(this, "list")?,
                "height",
                u.plus(
                    Number(
                        (u.number(u.send(
                            u.class("Math")?,
                            "min",
                            &[u.path(this, &["_data", "length"])?, Number(3.0)],
                        )?)) * (u.number(u.path(this, &["list", "rowHeight"])?)),
                    ),
                    Number((u.number(u.path(this, &["list", "margin"])?)) * (2.0)),
                ),
            )?;
            u.set(
                u.get(this, "list")?,
                "dataProvider",
                u.construct(
                    u.class("scaleform.clik.data.DataProvider")?,
                    &[u.get(this, "_data")?],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_data", u.list(&[]))?;
        u.set(this, "_rollX", Number(0.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod quest_list_render {
    use super::*;
    pub const QUEST_LIST_RENDER: Panel = Panel {
        name: "survarium.quest.QuestListRender",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("questIcon", Kind::Reference),
            Field("textFieldTime", Kind::Reference),
            Field("_start_time", Kind::Int),
            Method("timerStep", timer_step),
            Method("setData", set_data),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: Some(build),
    };

    fn timer_step(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_data = Value::arg(args, 0);
        u.set(this, "data", new_data)?;
        if u.truth(u.get(this, "_data")?) {
            u.set(this, "_start_time", u.path(this, &["_data", "start_time"])?)?;
        }
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "configUI",
            &[],
        )?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "constraintsDisabled", Flag(true))?;
        u.set(
            u.get(this, "textFieldTime")?,
            "defaultTextFormat",
            u.send(u.get(this, "textFieldTime")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let time_left: Value;
        if !(u.truth(u.get(this, "data")?)) {
            u.set(u.get(this, "questIcon")?, "visible", Flag(false))?;
            u.set(u.get(this, "textFieldTime")?, "text", u.text(""))?;
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "_data")?,
            "name",
            u.path(this, &["_data", "quest_label"])?,
        )?;
        if ((u.truth(u.get(this, "enabled")?)) && (u.truth(u.get(this, "_data")?)))
            && (u.truth(u.path(this, &["_data", "time_limit"])?))
            && u.truth(u.get(this, "textFieldTime")?)
        {
            time_left = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    Number(
                        (u.number(u.path(this, &["_data", "time_limit"])?))
                            - ((u.number(u.send(
                                u.class("survarium.controls.QuestWindow")?,
                                "getTime",
                                &[],
                            )?)) - (u.number(u.get(this, "_start_time")?))),
                    ),
                ],
            )?)));
            u.set(
                u.get(this, "textFieldTime")?,
                "text",
                u.send(u.class("survarium.Util")?, "getTimeString", &[time_left])?,
            )?;
        }
        u.set(u.get(this, "questIcon")?, "visible", Flag(true))?;
        u.send(
            u.get(this, "questIcon")?,
            "gotoAndStop",
            &[u.plus(u.path(this, &["_data", "quest_icon"])?, Number(1.0))],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.ListItemRenderer", &[])?;
        u.send(
            u.send(u.class("MainScene")?, "getTimerInstance", &[])?,
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER")?,
                u.get(this, "timerStep")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(
            this,
            "_tooltipRendererName",
            u.text("SrvProfileTipRenderer"),
        )?;
        Ok(Undefined)
    }
}
