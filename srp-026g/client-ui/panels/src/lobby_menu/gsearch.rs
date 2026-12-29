use super::*;

pub mod lobby_game_load {
    use super::*;
    pub const LOBBY_GAME_LOAD: Panel = Panel {
        name: "survarium.gsearch.LobbyGameLoad",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("_twist", Kind::Int),
            Field("_last", Kind::Reference),
            Write("twist", set_twist),
            Method("showLast", show_last),
        ],
        instance: &[
            Field("_backImage", Kind::Reference),
            Field("_backPicture", Kind::Reference),
            Field("_backShown", Kind::Reference),
            Field("_frontTopImage", Kind::Reference),
            Field("_frontBottomImage", Kind::Reference),
            Field("layoutData", Kind::Reference),
            Field("label_status", Kind::Reference),
            Field("levelLabel", Kind::Reference),
            Field("textDescription", Kind::Reference),
            Field("loading", Kind::Reference),
            Field("_bottomContainer", Kind::Reference),
            Method("init", init),
            Method("initLocal", init_local),
            Write("level", set_level),
            Field("_icon", Kind::Uint),
            Method("setMode", set_mode),
            Method("showIcon", show_icon),
            Method("sortLevelName", sort_level_name),
            Write("status", set_status),
            Write("description", set_description),
            Method("backgroundImage", background_image),
            Method("showBackground", show_background),
            Method("releaseBackground", release_background),
            Method("placeImages", place_images),
            Method("clearPlayers", clear_players),
            Method("addPlayer", add_player),
            Method("removePlayer", remove_player),
            Method("setData", set_data),
            Method("updateContent", update_content),
        ],
        start: None,
        create: Some(build),
    };

    fn init(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "init")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "placeImages")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn init_local(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[u.get(this, "label_status")?, u.text("label_status")],
        )?;
        Ok(Undefined)
    }

    fn set_level(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(
            u.path(this, &["levelLabel", "textLevel"])?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(
            u.path(this, &["levelLabel", "textLevel"])?,
            "multiline",
            Flag(false),
        )?;
        u.set(u.path(this, &["levelLabel", "textLevel"])?, "text", value)?;
        u.send(this, "sortLevelName", &[])?;
        Ok(Undefined)
    }

    fn set_twist(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.equals(value, u.get(this, "_twist")?) {
            return Ok(Undefined);
        }
        u.set(this, "_twist", value)?;
        u.send(this, "showLast", &[])?;
        Ok(Undefined)
    }

    fn show_last(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "_last")?.missing() {
            u.send(u.get(this, "_last")?, "showIcon", &[])?;
        }
        Ok(Undefined)
    }

    fn set_mode(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let icon = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))) as u32,
        ));
        u.set(u.class("survarium.gsearch.LobbyGameLoad")?, "_last", this)?;
        u.set(this, "_icon", icon)?;
        u.set(
            u.path(this, &["levelLabel", "textMode"])?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(u.path(this, &["levelLabel", "textMode"])?, "text", value)?;
        u.send(this, "showIcon", &[])?;
        Ok(Undefined)
    }

    fn show_icon(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.path(this, &["levelLabel", "modeIcon"])?,
            "gotoAndStop",
            &[u.plus(
                u.send(
                    u.class("SrvGameModeIcons")?,
                    "forTwist",
                    &[
                        u.get(this, "_icon")?,
                        u.get(u.class("survarium.gsearch.LobbyGameLoad")?, "_twist")?,
                    ],
                )?,
                Number(1.0),
            )],
        )?;
        u.send(this, "sortLevelName", &[])?;
        Ok(Undefined)
    }

    fn sort_level_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.path(this, &["levelLabel", "modeIcon"])?,
            "x",
            u.add(&[
                u.path(this, &["levelLabel", "textMode", "x"])?,
                u.path(this, &["levelLabel", "textMode", "textWidth"])?,
                Number(18.0),
            ]),
        )?;
        u.set(
            u.path(this, &["levelLabel", "textLevel"])?,
            "x",
            u.add(&[
                u.path(this, &["levelLabel", "modeIcon", "x"])?,
                u.path(this, &["levelLabel", "modeIcon", "width"])?,
                Number(16.0),
            ]),
        )?;
        let total_width = Number(f64::from(u.int(u.plus(
            u.path(this, &["levelLabel", "textLevel", "x"])?,
            u.path(this, &["levelLabel", "textLevel", "textWidth"])?,
        ))));
        u.set(
            u.get(this, "levelLabel")?,
            "x",
            Number(
                ((u.number(u.path(this, &["_frontBottomImage", "width"])?))
                    - (u.number(total_width)))
                    / (2.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_status(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.truth(u.get(this, "label_status")?) {
            u.set(u.get(this, "label_status")?, "text", value)?;
        }
        Ok(Undefined)
    }

    fn set_description(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "textDescription")?, "text", value)?;
        Ok(Undefined)
    }

    fn background_image(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.send(this, "releaseBackground", &[])?;
        u.set(this, "_backPicture", value)?;
        u.send(this, "showBackground", &[])?;
        u.send(this, "placeImages", &[])?;
        u.send(
            this,
            "addChildAt",
            &[u.get(this, "_bottomContainer")?, Number(0.0)],
        )?;
        u.send(
            this,
            "addChildAt",
            &[u.get(this, "_frontTopImage")?, Number(0.0)],
        )?;
        u.send(
            this,
            "addChildAt",
            &[u.get(this, "_backImage")?, Number(0.0)],
        )?;
        Ok(Undefined)
    }

    fn show_background(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.get(this, "_backShown")?.missing()) && (!u.get(this, "_backPicture")?.missing()) {
            u.set(
                this,
                "_backShown",
                u.send(
                    u.class("survarium.Picture")?,
                    "shown",
                    &[u.get(this, "_backPicture")?],
                )?,
            )?;
            u.send(
                u.get(this, "_backImage")?,
                "addChild",
                &[u.get(this, "_backShown")?],
            )?;
        }
        Ok(Undefined)
    }

    fn release_background(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "_backShown")?.missing() {
            u.send(
                u.get(this, "_backImage")?,
                "removeChild",
                &[u.get(this, "_backShown")?],
            )?;
            u.send(u.get(this, "_backShown")?, "unloadAndStop", &[])?;
            u.set(this, "_backShown", Null)?;
        }
        Ok(Undefined)
    }

    fn place_images(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let back_image_scale: Value;
        let scale_factor_top =
            Number((u.number(u.path(this, &["stage", "stageWidth"])?)) / (1920.0));
        _ = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        scale_factor_top,
                        Number((u.number(u.path(this, &["stage", "stageHeight"])?)) / (1080.0)),
                    ],
                )?,
            ],
        )?));
        u.set(u.get(this, "_frontTopImage")?, "scaleX", scale_factor_top)?;
        u.set(u.get(this, "_frontTopImage")?, "scaleY", scale_factor_top)?;
        u.set(u.get(this, "_bottomContainer")?, "scaleX", scale_factor_top)?;
        u.set(u.get(this, "_bottomContainer")?, "scaleY", scale_factor_top)?;
        let top_offset = Number((176.0) * (u.number(scale_factor_top)));
        let bottom_offset = Number((251.0) * (u.number(scale_factor_top)));
        let background_area = Number(
            ((u.number(u.path(this, &["stage", "stageHeight"])?)) - (u.number(top_offset)))
                - (u.number(bottom_offset)),
        );
        let image_w = Number(f64::from(u.int(
            if !u.get(this, "_backPicture")?.missing() {
                Number(f64::from(u.int(u.path(this, &["_backPicture", "WIDTH"])?)))
            } else {
                Number(0.0)
            },
        )));
        let image_h = Number(f64::from(u.int(
            if !u.get(this, "_backPicture")?.missing() {
                Number(f64::from(u.int(u.path(this, &["_backPicture", "HEIGHT"])?)))
            } else {
                Number(0.0)
            },
        )));
        if u.compare(image_h, Number(0.0), Comparison::Greater) {
            back_image_scale = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            scale_factor_top,
                            Number((u.number(background_area)) / (u.number(image_h))),
                        ],
                    )?,
                ],
            )?));
            u.set(u.get(this, "_backImage")?, "scaleX", back_image_scale)?;
            u.set(u.get(this, "_backImage")?, "scaleY", back_image_scale)?;
            u.set(
                u.get(this, "_backImage")?,
                "y",
                u.plus(
                    top_offset,
                    Number(
                        ((u.number(background_area))
                            - ((u.number(image_h)) * (u.number(back_image_scale))))
                            / (2.0),
                    ),
                ),
            )?;
            if (u.compare(
                top_offset,
                u.path(this, &["_backImage", "y"])?,
                Comparison::Less,
            )) || (u.compare(
                u.plus(
                    u.path(this, &["_backImage", "y"])?,
                    Number((u.number(image_h)) * (u.number(back_image_scale))),
                ),
                Number(
                    (u.number(u.path(this, &["stage", "stageHeight"])?))
                        - (u.number(bottom_offset)),
                ),
                Comparison::Less,
            )) {
                u.set(u.get(this, "_backImage")?, "y", top_offset)?;
            }
            u.set(
                u.get(this, "_backImage")?,
                "x",
                Number(
                    ((u.number(u.path(this, &["stage", "stageWidth"])?)) / (2.0))
                        - (((u.number(image_w)) * (u.number(back_image_scale))) / (2.0)),
                ),
            )?;
        }
        u.set(u.get(this, "_frontTopImage")?, "x", Number(0.0))?;
        u.set(u.get(this, "_frontTopImage")?, "y", Number(0.0))?;
        u.set(u.get(this, "_frontTopImage")?, "x", Number(0.0))?;
        u.set(u.get(this, "_frontTopImage")?, "y", Number(0.0))?;
        u.set(u.get(this, "_bottomContainer")?, "x", Number(0.0))?;
        u.set(
            u.get(this, "_bottomContainer")?,
            "y",
            Number(
                (u.number(u.path(this, &["stage", "stageHeight"])?))
                    - (u.number(u.path(this, &["_bottomContainer", "height"])?)),
            ),
        )?;
        u.set(u.get(this, "label_status")?, "visible", Flag(false))?;
        u.set(u.get(this, "levelLabel")?, "y", Number(281.0))?;
        u.send(this, "sortLevelName", &[])?;
        u.set(
            u.get(this, "textDescription")?,
            "x",
            Number(
                ((u.number(u.path(this, &["_frontBottomImage", "width"])?))
                    - (u.number(u.path(this, &["textDescription", "width"])?)))
                    / (2.0),
            ),
        )?;
        u.set(u.get(this, "textDescription")?, "y", Number(440.0))?;
        u.set(u.get(this, "textDescription")?, "height", Number(112.0))?;
        u.set(
            u.get(this, "loading")?,
            "x",
            u.plus(
                Number(
                    ((u.number(u.path(this, &["_frontBottomImage", "width"])?))
                        - (u.number(u.path(this, &["loading", "width"])?)))
                        / (2.0),
                ),
                Number(4.0),
            ),
        )?;
        u.set(u.get(this, "loading")?, "y", Number(367.0))?;
        u.set(
            u.path(this, &["loading", "_percent"])?,
            "visible",
            Flag(false),
        )?;
        Ok(Undefined)
    }

    fn clear_players(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn add_player(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn remove_player(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn update_content(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_backImage", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            this,
            "_frontTopImage",
            u.construct(u.class("Bitmap")?, &[])?,
        )?;
        u.set(
            this,
            "_frontBottomImage",
            u.construct(u.class("Bitmap")?, &[])?,
        )?;
        u.set(
            this,
            "_bottomContainer",
            u.construct(u.class("MovieClip")?, &[])?,
        )?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "stop", &[])?;
        u.set(
            u.get(this, "_frontTopImage")?,
            "bitmapData",
            u.cast(
                u.construct(u.class("LoadingTop")?, &[])?,
                u.class("BitmapData")?,
            ),
        )?;
        u.set(
            u.get(this, "_frontBottomImage")?,
            "bitmapData",
            u.cast(
                u.construct(u.class("LoadingBottom")?, &[])?,
                u.class("BitmapData")?,
            ),
        )?;
        u.send(this, "addChild", &[u.get(this, "_bottomContainer")?])?;
        u.send(
            u.get(this, "_bottomContainer")?,
            "addChild",
            &[u.get(this, "_frontBottomImage")?],
        )?;
        u.send(
            u.get(this, "_bottomContainer")?,
            "addChild",
            &[u.get(this, "textDescription")?],
        )?;
        u.send(
            u.get(this, "_bottomContainer")?,
            "addChild",
            &[u.get(this, "levelLabel")?],
        )?;
        u.send(
            u.get(this, "_bottomContainer")?,
            "addChild",
            &[u.get(this, "loading")?],
        )?;
        u.send(this, "setMode", &[u.text(""), Number(1.0)])?;
        u.set(
            u.get(this, "_frontTopImage")?,
            "smoothing",
            u.set(u.get(this, "_frontBottomImage")?, "smoothing", Flag(true))?,
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "initLocal")?, u.text("label_status")],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "init")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod lobby_game_search {
    use super::*;
    pub const LOBBY_GAME_SEARCH: Panel = Panel {
        name: "survarium.gsearch.LobbyGameSearch",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textTime", Kind::Reference),
            Field("textSearchLabel", Kind::Reference),
            Field("rangeLabel", Kind::Reference),
            Field("matchSearchProgress", Kind::Reference),
            Field("progressIndicator", Kind::Reference),
            Field("rangeGate", Kind::Reference),
            Field("arrowLine", Kind::Reference),
            Field("columnsContainer", Kind::Reference),
            Field("label_sync", Kind::Reference),
            Field("label_sync_fr", Kind::Reference),
            Field("_dots", Kind::String),
            Field("_startTime", Kind::Int),
            Field("columnCount", Kind::Uint),
            Field("columnRenderers", Kind::Reference),
            Field("maxColumnValue", Kind::Uint),
            Field("maxColumnHeight", Kind::Uint),
            Field("MIN_VALUE", Kind::Uint),
            Field("_timer", Kind::Reference),
            Write("x", set_x),
            Write("y", set_y),
            Method("onTimerUpdate", on_timer_update),
            Method("updateDots", update_dots),
            Method("updateTime", update_time),
            Method("setSearchRange", set_search_range),
            Method("init", init),
            Method("playIndicator", play_indicator),
            Method("close", close),
            Method("setSearchProperties", set_search_properties),
            Method("updateCountHint", update_count_hint),
            Write("sync_text", set_sync_text),
            Write("currentTime", set_current_time),
            Write("averageTime", set_average_time),
            Method("reset_sync", reset_sync),
            Method("setPlace", set_place),
            Method("leaveQuenue", leave_quenue),
        ],
        start: None,
        create: Some(build),
    };

    fn set_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "MovieClip", "x", Number(f64::from(u.int(value))))?;
        Ok(Undefined)
    }

    fn set_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "MovieClip", "y", Number(f64::from(u.int(value))))?;
        Ok(Undefined)
    }

    fn on_timer_update(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let time_string = u.coerce(
            u.send(
                u.class("survarium.Util")?,
                "getTimeString",
                &[u.plus(
                    u.get(this, "_startTime")?,
                    u.path(this, &["_timer", "currentCount"])?,
                )],
            )?,
            Kind::String,
        );
        u.set(this, "currentTime", time_string)?;
        u.send(this, "updateDots", &[])?;
        Ok(Undefined)
    }

    fn update_dots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_dots", u.plus(u.get(this, "_dots")?, u.text(".")))?;
        u.set(
            u.get(this, "textSearchLabel")?,
            "text",
            u.plus(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("search_label")],
                )?,
                u.get(this, "_dots")?,
            ),
        )?;
        if u.equals(u.path(this, &["_dots", "length"])?, Number(3.0)) {
            u.set(this, "_dots", u.text(""))?;
        }
        Ok(Undefined)
    }

    fn update_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let start_time = Number(f64::from(u.int(Value::arg(args, 0))));

        u.set(this, "_startTime", start_time)?;
        u.send(u.get(this, "_timer")?, "reset", &[])?;
        u.send(u.get(this, "_timer")?, "start", &[])?;
        let time_string = u.coerce(
            u.send(
                u.class("survarium.Util")?,
                "getTimeString",
                &[u.get(this, "_startTime")?],
            )?,
            Kind::String,
        );
        u.set(this, "currentTime", time_string)?;
        Ok(Undefined)
    }

    fn set_search_range(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut min_level = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let mut max_level = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut column: Value;
        let mut from_level: Value;
        let mut to_level: Value;
        let mut highlight: Value;
        let line = u.path(this, &["matchSearchProgress", "whiteLine"])?;
        let gate = u.path(this, &["matchSearchProgress", "rangeGate"])?;
        let column_total = Number(f64::from(
            u.int(u.path(this, &["columnRenderers", "length"])?) as u32,
        ));
        min_level = Number(f64::from(u.int(u.send(
            u.class("survarium.Util")?,
            "equipmentLevel",
            &[min_level],
        )?) as u32));
        max_level = Number(f64::from(u.int(u.send(
            u.class("survarium.Util")?,
            "equipmentLevel",
            &[max_level],
        )?) as u32));
        let span = Number(f64::from(
            u.int(Number((u.number(max_level)) - (u.number(min_level)))),
        ));
        let step = Number(
            ((u.number(u.get(line, "width")?)) - (5.0))
                / ((u.number(u.get(this, "columnCount")?)) - (1.0)),
        );
        if u.equals(span, Number(0.0)) {
            u.set(
                gate,
                "x",
                Number(f64::from(u.int(u.add(&[
                    u.get(line, "x")?,
                    Number(((u.number(min_level)) - (1.0)) * (u.number(step))),
                    Number(2.0),
                ])))),
            )?;
            u.set(gate, "width", Number(1.0))?;
            u.set(
                u.get(this, "rangeLabel")?,
                "text",
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("search_range")],
                    )?,
                    u.text(":"),
                    u.send(min_level, "toString", &[])?,
                ]),
            )?;
        } else {
            u.set(
                gate,
                "x",
                Number(f64::from(u.int(u.add(&[
                    u.get(line, "x")?,
                    Number(((u.number(min_level)) - (1.0)) * (u.number(step))),
                    Number(2.0),
                ])))),
            )?;
            u.set(
                gate,
                "width",
                u.plus(Number((u.number(span)) * (u.number(step))), Number(1.0)),
            )?;
            u.set(
                u.get(this, "rangeLabel")?,
                "text",
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("search_range")],
                    )?,
                    u.text(":"),
                    u.send(min_level, "toString", &[])?,
                    u.text("–"),
                    u.send(max_level, "toString", &[])?,
                ]),
            )?;
        }
        let mut i = Number(0.0);

        while u.compare(i, column_total, Comparison::Less) {
            u.iteration()?;
            column = u.at(u.get(this, "columnRenderers")?, i)?;
            from_level = Number(f64::from(u.int(if u.equals(i, Number(0.0)) {
                Number(1.0)
            } else {
                u.plus(
                    u.get(
                        u.at(
                            u.get(this, "columnRenderers")?,
                            Number((u.number(i)) - (1.0)),
                        )?,
                        "level",
                    )?,
                    Number(1.0),
                )
            })));
            to_level = Number(f64::from(u.int(u.get(column, "level")?)));
            if (u.compare(from_level, min_level, Comparison::Less))
                || (u.compare(to_level, max_level, Comparison::Greater))
            {
                u.set(
                    u.get(column, "transform")?,
                    "colorTransform",
                    u.construct(u.class("ColorTransform")?, &[])?,
                )?;
                u.set(column, "alpha", Number(0.15))?;
            } else {
                highlight = u.construct(u.class("ColorTransform")?, &[])?;
                u.set(highlight, "color", Number(16758295.0))?;
                u.set(u.get(column, "transform")?, "colorTransform", highlight)?;
                u.set(column, "alpha", Number(1.0))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn init(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "visible")?)) {
            u.set(this, "enabled", Flag(true))?;
            u.set(this, "visible", Flag(true))?;
            u.set(this, "_startTime", Number(0.0))?;
            u.send(u.get(this, "_timer")?, "reset", &[])?;
            u.send(u.get(this, "_timer")?, "start", &[])?;
            u.send(this, "playIndicator", &[])?;
            u.send(this, "onTimerUpdate", &[Null])?;
        }
        Ok(Undefined)
    }

    fn play_indicator(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(
            u.path(this, &["progressIndicator", "currentFrame"])?,
            Number(1.0),
        ) {
            u.send(
                u.get(this, "progressIndicator")?,
                "gotoAndPlay",
                &[Number(2.0)],
            )?;
        }
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "enabled", Flag(false))?;
        u.set(this, "visible", Flag(false))?;
        u.send(u.get(this, "_timer")?, "stop", &[])?;
        Ok(Undefined)
    }

    fn set_search_properties(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut columns = Value::arg(args, 0);

        let mut raw: Value;

        let mut column: Value;
        let mut column_value: Value;
        let mut column_level: Value;
        let groups = u.list(&[
            u.record(&[("level", Number(1.0)), ("value", Number(0.0))]),
            u.record(&[("level", Number(2.0)), ("value", Number(0.0))]),
            u.record(&[("level", Number(3.0)), ("value", Number(0.0))]),
        ]);
        {
            let iteration_values = columns;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                raw = u.at(iteration_values, key_of)?;
                {
                    let target_obj = u.at(
                        groups,
                        Number(
                            (u.number(u.send(
                                u.class("survarium.Util")?,
                                "equipmentLevel",
                                &[u.get(raw, "level")?],
                            )?)) - (1.0),
                        ),
                    )?;
                    u.set(
                        target_obj,
                        "value",
                        u.plus(
                            u.get(target_obj, "value")?,
                            Number(f64::from(u.int(u.get(raw, "value")?))),
                        ),
                    )?
                };
            }
        }
        columns = groups;
        let column_total = Number(f64::from(u.int(u.get(columns, "length")?) as u32));
        u.set(this, "columnCount", column_total)?;
        let line = u.path(this, &["matchSearchProgress", "whiteLine"])?;
        let step = Number(
            ((u.number(u.get(line, "width")?)) - (5.0))
                / ((u.number(u.get(this, "columnCount")?)) - (1.0)),
        );
        u.set(this, "maxColumnValue", u.get(this, "MIN_VALUE")?)?;
        let mut i = Number(0.0);

        while u.compare(i, column_total, Comparison::Less) {
            u.iteration()?;
            u.set(
                this,
                "maxColumnValue",
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        u.get(this, "maxColumnValue")?,
                        u.get(u.at(columns, i)?, "value")?,
                    ],
                )?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        i = Number(0.0);

        while u.compare(i, column_total, Comparison::Less) {
            u.iteration()?;
            if !(u.truth(u.at(u.get(this, "columnRenderers")?, i)?)) {
                column = u.construct(u.class("ColumnSearchProgress")?, &[])?;
                u.send(
                    column,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                        u.get(this, "updateCountHint")?,
                    ],
                )?;
                u.send(
                    column,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                        u.get(this, "updateCountHint")?,
                    ],
                )?;
                u.set(
                    u.get(column, "transform")?,
                    "colorTransform",
                    u.construct(u.class("ColorTransform")?, &[])?,
                )?;
                u.set(column, "alpha", Number(0.15))?;
                u.send(u.get(this, "columnRenderers")?, "push", &[column])?;
            } else {
                column = u.at(u.get(this, "columnRenderers")?, i)?;
            }
            u.set(column, "y", Number((u.number(u.get(line, "y")?)) - (6.0)))?;
            u.set(
                column,
                "x",
                Number(f64::from(u.int(u.plus(
                    u.get(line, "x")?,
                    Number((u.number(step)) * (u.number(i))),
                )))),
            )?;
            u.set(u.get(column, "mc_back")?, "width", step)?;
            u.set(
                u.get(column, "mc_back")?,
                "height",
                u.get(this, "maxColumnHeight")?,
            )?;
            u.set(
                u.get(column, "mc_back")?,
                "x",
                Number(((5.0) - (u.number(step))) / (2.0)),
            )?;
            column_value = Number(f64::from(u.int(u.get(u.at(columns, i)?, "value")?)));
            column_level = Number(f64::from(u.int(u.get(u.at(columns, i)?, "level")?)));
            u.set(
                u.get(column, "mc_column")?,
                "height",
                Number(
                    (u.number(u.get(this, "maxColumnHeight")?))
                        * ((u.number(column_value)) / (u.number(u.get(this, "maxColumnValue")?))),
                ),
            )?;
            u.set(column, "value", column_value)?;
            u.set(column, "level", column_level)?;
            u.send(u.get(this, "columnsContainer")?, "addChild", &[column])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn update_count_hint(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let column = u.cast(u.get(event, "target")?, u.class("MovieClip")?);
        let hint_field = u.path(this, &["matchSearchProgress", "textFieldHint"])?;
        if u.equals(
            u.get(event, "type")?,
            u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
        ) {
            u.set(hint_field, "visible", Flag(true))?;
            u.set(hint_field, "text", u.string(u.get(column, "value")?))?;
            u.set(
                hint_field,
                "textColor",
                if u.equals(u.get(column, "alpha")?, Number(1.0)) {
                    Number(16758295.0)
                } else {
                    Number(7236716.0)
                },
            )?;
            u.set(
                hint_field,
                "x",
                u.plus(
                    Number(
                        (u.number(u.get(column, "x")?))
                            - ((u.number(u.get(hint_field, "textWidth")?)) / (2.0)),
                    ),
                    Number(3.0),
                ),
            )?;
            u.set(
                hint_field,
                "y",
                Number(
                    ((u.number(u.get(column, "y")?)) - (u.number(u.get(column, "height")?)))
                        - (18.0),
                ),
            )?;
        } else {
            u.set(hint_field, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn set_sync_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if (!(u.truth(u.send(this, "contains", &[u.get(this, "label_sync")?])?)))
            || (!u.equals(u.path(this, &["label_sync", "text"])?, value))
        {
            u.send(this, "addChild", &[u.get(this, "label_sync")?])?;
            u.set(
                u.get(this, "label_sync")?,
                "x",
                u.plus(u.path(this, &["matchSearchProgress", "x"])?, Number(4.0)),
            )?;
            u.set(u.get(this, "textTime")?, "visible", Flag(false))?;
            u.set(u.get(this, "textSearchLabel")?, "visible", Flag(false))?;
            u.set(u.get(this, "rangeLabel")?, "visible", Flag(false))?;
            u.set(u.get(this, "progressIndicator")?, "visible", Flag(false))?;
            u.send(
                u.get(this, "progressIndicator")?,
                "gotoAndStop",
                &[Number(1.0)],
            )?;
            u.set(u.get(this, "rangeGate")?, "visible", Flag(false))?;
            u.set(u.get(this, "arrowLine")?, "visible", Flag(false))?;
            u.set(u.get(this, "columnsContainer")?, "visible", Flag(false))?;
            u.set(u.get(this, "label_sync")?, "text", value)?;
            u.set(
                u.get(this, "label_sync")?,
                "y",
                u.plus(
                    Number(
                        ((74.0) - (u.number(u.path(this, &["label_sync", "textHeight"])?))) / (2.0),
                    ),
                    Number(6.0),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn set_current_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "textTime")?, "text", value)?;
        Ok(Undefined)
    }

    fn set_average_time(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn reset_sync(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "contains", &[u.get(this, "label_sync")?])?) {
            u.send(this, "removeChild", &[u.get(this, "label_sync")?])?;
            u.set(u.get(this, "textTime")?, "visible", Flag(true))?;
            u.set(u.get(this, "textSearchLabel")?, "visible", Flag(true))?;
            u.set(u.get(this, "rangeLabel")?, "visible", Flag(true))?;
            u.send(this, "playIndicator", &[])?;
            u.set(u.get(this, "progressIndicator")?, "visible", Flag(true))?;
            u.set(u.get(this, "rangeGate")?, "visible", Flag(true))?;
            u.set(u.get(this, "arrowLine")?, "visible", Flag(true))?;
            u.set(u.get(this, "columnsContainer")?, "visible", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn set_place(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn leave_quenue(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("leave_queue")],
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "columnsContainer",
            u.construct(u.class("MovieClip")?, &[])?,
        )?;
        u.set(this, "label_sync", u.construct(u.class("TextField")?, &[])?)?;
        u.set(this, "_dots", u.text(""))?;
        u.set(this, "columnCount", Number(3.0))?;
        u.set(
            this,
            "columnRenderers",
            u.construct(u.class("Array")?, &[])?,
        )?;
        u.set(this, "maxColumnValue", Number(100.0))?;
        u.set(this, "maxColumnHeight", Number(17.0))?;
        u.set(this, "MIN_VALUE", Number(30.0))?;
        u.set(
            this,
            "_timer",
            u.construct(u.class("Timer")?, &[Number(1000.0)])?,
        )?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "stop", &[])?;
        u.set(this, "y", u.plus(u.get(this, "y")?, Number(1.0)))?;
        u.set(
            this,
            "textTime",
            u.path(this, &["matchSearchProgress", "labelText", "textField"])?,
        )?;
        u.set(
            this,
            "textSearchLabel",
            u.path(
                this,
                &["matchSearchProgress", "labelSearchText", "textField"],
            )?,
        )?;
        u.set(
            this,
            "rangeLabel",
            u.path(this, &["matchSearchProgress", "textFieldRange"])?,
        )?;
        u.set(
            this,
            "progressIndicator",
            u.path(this, &["matchSearchProgress", "progressIndicator"])?,
        )?;
        u.set(
            this,
            "rangeGate",
            u.path(this, &["matchSearchProgress", "rangeGate"])?,
        )?;
        u.set(
            this,
            "arrowLine",
            u.path(this, &["matchSearchProgress", "whiteLine"])?,
        )?;
        {
            let target_obj = u.get(this, "textSearchLabel")?;
            u.set(
                target_obj,
                "y",
                u.plus(u.get(target_obj, "y")?, Number(2.0)),
            )?
        };
        {
            let target_obj = u.get(this, "arrowLine")?;
            u.set(
                target_obj,
                "y",
                u.plus(u.get(target_obj, "y")?, Number(3.0)),
            )?
        };
        let hint_field = u.path(this, &["matchSearchProgress", "textFieldHint"])?;
        u.set(hint_field, "visible", Flag(false))?;
        u.send(
            u.get(this, "matchSearchProgress")?,
            "addChild",
            &[u.get(this, "columnsContainer")?],
        )?;
        {
            let target_obj = u.get(this, "textTime")?;
            u.set(
                target_obj,
                "width",
                u.plus(u.get(target_obj, "width")?, Number(55.0)),
            )?
        };
        let time_format = u.send(u.get(this, "textTime")?, "getTextFormat", &[])?;
        u.set(
            time_format,
            "align",
            u.get(u.class("TextFormatAlign")?, "CENTER")?,
        )?;
        u.set(u.get(this, "label_sync")?, "width", Number(216.0))?;
        u.set(u.get(this, "label_sync")?, "height", Number(105.0))?;
        u.set(u.get(this, "label_sync")?, "multiline", Flag(true))?;
        u.set(u.get(this, "label_sync")?, "wordWrap", Flag(true))?;
        u.set(u.get(this, "label_sync")?, "selectable", Flag(false))?;
        u.set(
            this,
            "label_sync_fr",
            u.construct(
                u.class("TextFormat")?,
                &[
                    u.text("calibri"),
                    Number(16.0),
                    Number(16777215.0),
                    Flag(true),
                ],
            )?,
        )?;
        u.set(u.get(this, "label_sync_fr")?, "leading", Number(-3.0))?;
        u.set(
            u.get(this, "label_sync_fr")?,
            "align",
            u.get(u.class("TextFormatAlign")?, "CENTER")?,
        )?;
        u.set(
            u.get(this, "label_sync")?,
            "defaultTextFormat",
            u.get(this, "label_sync_fr")?,
        )?;
        u.set(
            u.get(this, "label_sync")?,
            "filters",
            u.list(&[u.construct(
                u.class("DropShadowFilter")?,
                &[
                    Number(0.0),
                    Number(0.0),
                    Number(0.0),
                    Number(1.0),
                    Number(9.0),
                    Number(9.0),
                    Number(1.5),
                ],
            )?]),
        )?;
        u.send(
            u.get(this, "_timer")?,
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER")?,
                u.get(this, "onTimerUpdate")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod match_making_settings {
    use super::*;
    pub const MATCH_MAKING_SETTINGS: Panel = Panel {
        name: "survarium.gsearch.MatchMakingSettings",
        base: "MovieClip",
        interfaces: &[],
        shared: &[
            Field("TOURNAMENT_SELECTED", Kind::String),
            Field("TOURNAMENT_DESELECTED", Kind::String),
        ],
        instance: &[
            Field("checkBoxPVP", Kind::Reference),
            Field("checkBoxPVE", Kind::Reference),
            Field("checkBoxRankBattle", Kind::Reference),
            Field("checkBoxTournamentBattle", Kind::Reference),
            Field("checkBoxTrainingBattle", Kind::Reference),
            Field("_enabled", Kind::Boolean),
            Field("pvpGame", Kind::Reference),
            Field("clanGame", Kind::Reference),
            Field("freeGame", Kind::Reference),
            Field("trainingGame", Kind::Reference),
            Field("background", Kind::Reference),
            Field("checkBoxClan", Kind::Reference),
            Field("checkBoxCharging", Kind::Reference),
            Field("checkBoxTeam", Kind::Reference),
            Field("_selectCall", Kind::Boolean),
            Field("botsGame", Kind::Reference),
            Field("checkBoxBots", Kind::Reference),
            Method("configUI", config_ui),
            Method("setEnabled", set_enabled),
            Method("selectClanMatchCheckbox", select_clan_match_checkbox),
            Method("deselectClanMatchCheckbox", deselect_clan_match_checkbox),
            Method("updateClanStatus", update_clan_status),
            Method("updateSquadStatus", update_squad_status),
            Method("updateButtonEnabled", update_button_enabled),
            Method("updateLayout", update_layout),
            Method("initLocal", init_local),
            Method("setTournamentResult", set_tournament_result),
            Method("showCloseMessage", show_close_message),
            Method("closeWindow", close_window),
            Method("onTournamentSelected", on_tournament_selected),
            Method("addBots", add_bots),
            Method("updateBots", update_bots),
            Method("onBots", on_bots),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "configUI")?,
            ],
        )?;
        u.set(
            this,
            "checkBoxClan",
            u.path(this, &["clanGame", "checkBoxClan"])?,
        )?;
        u.set(
            this,
            "checkBoxRankBattle",
            u.path(this, &["clanGame", "checkBoxRankBattle"])?,
        )?;
        u.set(
            this,
            "checkBoxTournamentBattle",
            u.path(this, &["clanGame", "checkBoxTournamentBattle"])?,
        )?;
        u.set(
            this,
            "checkBoxTrainingBattle",
            u.path(this, &["trainingGame", "checkBoxTrainingBattle"])?,
        )?;
        u.set(
            this,
            "checkBoxPVP",
            u.path(this, &["pvpGame", "checkBoxPVP"])?,
        )?;
        u.set(
            this,
            "checkBoxCharging",
            u.path(this, &["pvpGame", "checkBoxCharging"])?,
        )?;
        u.set(
            this,
            "checkBoxTeam",
            u.path(this, &["pvpGame", "checkBoxTeam"])?,
        )?;
        u.set(
            this,
            "checkBoxPVE",
            u.path(this, &["freeGame", "checkBoxPVE"])?,
        )?;
        u.set(
            u.get(this, "checkBoxClan")?,
            "enabled",
            u.set(u.get(this, "checkBoxPVP")?, "enabled", Flag(false))?,
        )?;
        u.set(u.get(this, "checkBoxPVP")?, "selected", Flag(true))?;
        u.set(u.get(this, "checkBoxCharging")?, "iconIndex", Number(6.0))?;
        u.set(u.get(this, "checkBoxTeam")?, "iconIndex", Number(0.0))?;
        u.set(u.get(this, "checkBoxRankBattle")?, "iconIndex", Number(1.0))?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "iconIndex",
            Number(4.0),
        )?;
        u.send(this, "addBots", &[])?;
        // A newly opened menu may already have its dictionary. Registration
        // then calls initLocal immediately, so bind the children first.
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "initLocal")?, u.text("label_status")],
        )?;
        u.send(this, "updateLayout", &[])?;
        Ok(Undefined)
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_enabled", value)?;
        u.send(this, "updateButtonEnabled", &[])?;
        Ok(Undefined)
    }

    fn select_clan_match_checkbox(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_selectCall", Flag(true))?;
        u.send(this, "setTournamentResult", &[Flag(true)])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(
                    u.class("survarium.gsearch.MatchMakingSettings")?,
                    "TOURNAMENT_SELECTED",
                )?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn deselect_clan_match_checkbox(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_selectCall", Flag(false))?;
        u.send(this, "setTournamentResult", &[Flag(true)])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(
                    u.class("survarium.gsearch.MatchMakingSettings")?,
                    "TOURNAMENT_DESELECTED",
                )?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn update_clan_status(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "updateButtonEnabled", &[])?;
        Ok(Undefined)
    }

    fn update_squad_status(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "updateButtonEnabled", &[])?;
        Ok(Undefined)
    }

    fn update_button_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let can_play_clan = Flag(u.truth({
            let test = {
                let test = Flag(u.equals(
                    u.get(u.class("survarium.controls.PlayerInfo")?, "clanState")?,
                    Number(3.0),
                ));
                if u.truth(test) {
                    test
                } else {
                    Flag(u.equals(
                        u.get(u.class("survarium.controls.PlayerInfo")?, "clanState")?,
                        Number(4.0),
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isInSquad")?)))
            }
        }));
        u.set(
            u.get(this, "checkBoxPVP")?,
            "enabled",
            u.set(u.get(this, "checkBoxClan")?, "enabled", {
                let test = u.get(this, "_enabled")?;
                if !u.truth(test) { test } else { can_play_clan }
            })?,
        )?;
        if !(u.truth(can_play_clan)) && u.truth(u.path(this, &["checkBoxClan", "selected"])?) {
            u.set(u.get(this, "checkBoxClan")?, "selected", Flag(false))?;
            u.set(u.get(this, "checkBoxPVP")?, "selected", Flag(true))?;
            u.set(this, "_selectCall", Flag(false))?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("Event")?,
                    &[u.get(
                        u.class("survarium.gsearch.MatchMakingSettings")?,
                        "TOURNAMENT_DESELECTED",
                    )?],
                )?],
            )?;
        }
        u.send(this, "updateLayout", &[])?;
        u.send(this, "updateBots", &[])?;
        Ok(Undefined)
    }

    fn update_layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "checkBoxCharging")?,
            "visible",
            u.set(
                u.get(this, "checkBoxTeam")?,
                "visible",
                u.path(this, &["checkBoxPVP", "selected"])?,
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxRankBattle")?,
            "visible",
            u.set(
                u.get(this, "checkBoxTournamentBattle")?,
                "visible",
                u.path(this, &["checkBoxClan", "selected"])?,
            )?,
        )?;
        u.set(
            u.path(this, &["pvpGame", "sectionBack"])?,
            "height",
            if u.equals(u.path(this, &["checkBoxPVP", "selected"])?, Flag(true)) {
                Number(100.0)
            } else {
                Number(41.0)
            },
        )?;
        u.set(
            u.path(this, &["clanGame", "sectionBack"])?,
            "height",
            if u.equals(u.path(this, &["checkBoxClan", "selected"])?, Flag(true)) {
                Number(100.0)
            } else {
                Number(41.0)
            },
        )?;
        u.set(
            u.get(this, "botsGame")?,
            "y",
            Number(f64::from(u.int(u.plus(
                u.path(this, &["pvpGame", "y"])?,
                u.path(this, &["pvpGame", "sectionBack", "height"])?,
            )))),
        )?;
        u.set(
            u.get(this, "freeGame")?,
            "y",
            Number(f64::from(u.int(u.plus(
                u.path(this, &["botsGame", "y"])?,
                u.path(this, &["botsGame", "sectionBack", "height"])?,
            )))),
        )?;
        u.set(
            u.get(this, "clanGame")?,
            "y",
            Number(f64::from(u.int(u.plus(
                u.path(this, &["freeGame", "y"])?,
                u.path(this, &["freeGame", "sectionBack", "height"])?,
            )))),
        )?;
        u.set(
            u.get(this, "trainingGame")?,
            "y",
            Number(f64::from(u.int(u.plus(
                u.path(this, &["clanGame", "y"])?,
                u.path(this, &["clanGame", "sectionBack", "height"])?,
            )))),
        )?;
        u.set(
            u.get(this, "background")?,
            "height",
            u.add(&[
                u.path(this, &["trainingGame", "y"])?,
                u.path(this, &["trainingGame", "sectionBack", "height"])?,
                Number(10.0),
            ]),
        )?;
        Ok(Undefined)
    }

    fn init_local(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "checkBoxPVP")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_PVP")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxClan")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_clan_match")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxPVE")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_PVE")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_training_match")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("match_settings_checkbox_tournament_match")],
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxCharging")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("match_settings_checkbox_battery_charge")],
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxTeam")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("match_settings_checkbox_team_match")],
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxRankBattle")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("match_settings_checkbox_rank_match")],
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "focusable",
            u.set(
                u.get(this, "checkBoxPVP")?,
                "focusable",
                u.set(
                    u.get(this, "checkBoxTournamentBattle")?,
                    "focusable",
                    Flag(false),
                )?,
            )?,
        )?;
        u.set(u.get(this, "checkBoxRankBattle")?, "selected", Flag(false))?;
        u.send(
            u.get(this, "checkBoxPVP")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onTournamentSelected")?],
        )?;
        u.send(
            u.get(this, "checkBoxClan")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onTournamentSelected")?],
        )?;
        u.set(
            u.get(this, "checkBoxPVP")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "checkBoxCharging")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "checkBoxTeam")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "checkBoxPVE")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "checkBoxClan")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "checkBoxRankBattle")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "checkBoxPVP")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_PVP_hint")],
                )?,
            )]),
        )?;
        u.set(
            u.get(this, "checkBoxCharging")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_battery_charge_hint")],
                )?,
            )]),
        )?;
        u.set(
            u.get(this, "checkBoxTeam")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_team_match_hint")],
                )?,
            )]),
        )?;
        u.set(
            u.get(this, "checkBoxPVE")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_PVE_hint")],
                )?,
            )]),
        )?;
        u.set(
            u.get(this, "checkBoxClan")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_clan_match_hint")],
                )?,
            )]),
        )?;
        u.set(
            u.get(this, "checkBoxRankBattle")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_rank_match_hint")],
                )?,
            )]),
        )?;
        u.set(
            u.get(this, "checkBoxTournamentBattle")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_tournament_match_hint")],
                )?,
            )]),
        )?;
        u.set(
            u.get(this, "checkBoxTrainingBattle")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("match_settings_checkbox_training_match_hint")],
                )?,
            )]),
        )?;
        u.send(this, "updateBots", &[])?;
        Ok(Undefined)
    }

    fn set_tournament_result(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let accepted = Flag(u.truth(Value::arg(args, 0)));

        let clan_selected = Flag(u.truth(if u.equals(accepted, Flag(true)) {
            u.get(this, "_selectCall")?
        } else {
            Flag(!(u.truth(u.get(this, "_selectCall")?)))
        }));
        u.set(u.get(this, "checkBoxClan")?, "selected", clan_selected)?;
        u.set(
            u.get(this, "checkBoxPVP")?,
            "selected",
            Flag(!(u.truth(u.path(this, &["checkBoxClan", "selected"])?))),
        )?;
        u.send(this, "updateLayout", &[])?;
        Ok(Undefined)
    }

    fn show_close_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let message_data = u.record(&[
            (
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[
                        if u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isCommander")?)
                        {
                            u.text("clan_window_close_message_commander")
                        } else {
                            u.text("clan_window_close_message")
                        },
                    ],
                )?,
            ),
            ("onYes", u.get(this, "closeWindow")?),
            (
                "label_ok",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("ok")],
                )?,
            ),
            (
                "label_cancel",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("cancel")],
                )?,
            ),
        ]);
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[
                u.text("apply"),
                message_data,
                Flag(true),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn close_window(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "deselectClanMatchCheckbox", &[])?;
        let clan_selected = Flag(u.truth(u.path(this, &["checkBoxClan", "selected"])?));
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("checkbox_tournament_match_clicked"), clan_selected],
        )?;
        Ok(Undefined)
    }

    fn on_tournament_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.equals(u.get(event, "target")?, u.get(this, "checkBoxPVP")?) {
            u.set(
                u.get(this, "checkBoxClan")?,
                "selected",
                Flag(!(u.truth(u.path(this, &["checkBoxPVP", "selected"])?))),
            )?;
        }
        let clan_selected = Flag(u.truth(u.path(this, &["checkBoxClan", "selected"])?));
        u.set(this, "_selectCall", clan_selected)?;
        if u.truth(u.path(this, &["checkBoxClan", "selected"])?) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("Event")?,
                    &[u.get(
                        u.class("survarium.gsearch.MatchMakingSettings")?,
                        "TOURNAMENT_SELECTED",
                    )?],
                )?],
            )?;
        } else {
            u.set(u.get(this, "checkBoxPVP")?, "selected", Flag(false))?;
            u.set(u.get(this, "checkBoxClan")?, "selected", Flag(true))?;
            u.send(this, "showCloseMessage", &[])?;
            u.send(this, "updateLayout", &[])?;
            return Ok(Undefined);
        }
        u.send(this, "updateLayout", &[])?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("checkbox_tournament_match_clicked"), clan_selected],
        )?;
        Ok(Undefined)
    }

    fn add_bots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let section = u.cast(
            u.builtin(Builtin::Definition, &[u.text("top_fla.trainingGame_44")])?,
            u.class("Class")?,
        );
        u.set(
            this,
            "botsGame",
            u.cast(u.construct(section, &[])?, u.class("MovieClip")?),
        )?;
        u.set(u.get(this, "botsGame")?, "name", u.text("botsGame"))?;
        u.set(
            u.get(this, "botsGame")?,
            "x",
            u.path(this, &["trainingGame", "x"])?,
        )?;
        u.send(this, "addChild", &[u.get(this, "botsGame")?])?;
        u.set(
            this,
            "checkBoxBots",
            u.cast(
                u.path(this, &["botsGame", "checkBoxTrainingBattle"])?,
                u.class("scaleform.clik.controls.Button")?,
            ),
        )?;
        u.set(u.get(this, "checkBoxBots")?, "focusable", Flag(false))?;
        u.set(
            u.get(this, "checkBoxBots")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.send(
            u.get(this, "checkBoxBots")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onBots")?],
        )?;
        Ok(Undefined)
    }

    fn update_bots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "checkBoxBots")?.missing() {
            return Ok(Undefined);
        }
        let mut allowed = Flag(u.truth(u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "mayCreate",
            &[],
        )?));
        let mut why = u.coerce(
            if u.truth(allowed) {
                u.text("")
            } else {
                u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "reasons",
                    &[],
                )?
            },
            Kind::String,
        );
        if ((u.truth(allowed))
            && (!u
                .get(u.class("survarium.rooms.RoomsWindow")?, "me")?
                .missing()))
            && (u.truth(u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "me")?,
                "botsOff",
                &[],
            )?))
        {
            allowed = Flag(false);
            why = u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_pvb_off")],
                )?,
                Kind::String,
            );
        }
        u.set(
            u.get(this, "checkBoxBots")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_pvb_title")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(
            u.get(this, "checkBoxBots")?,
            "data",
            u.record(&[(
                "name",
                if !u.equals(why, u.text("")) {
                    why
                } else {
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_pvb_hint")],
                    )?
                },
            )]),
        )?;
        u.set(u.get(this, "checkBoxBots")?, "enabled", {
            let test = u.get(this, "_enabled")?;
            if !u.truth(test) { test } else { allowed }
        })?;
        u.set(u.get(this, "checkBoxBots")?, "mouseEnabled", Flag(true))?;
        u.set(u.get(this, "checkBoxBots")?, "selected", Flag(false))?;
        Ok(Undefined)
    }

    fn on_bots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "updateBots", &[])?;
        if (!(u.truth(u.path(this, &["checkBoxBots", "enabled"])?)))
            || (u
                .get(u.class("survarium.rooms.RoomsWindow")?, "me")?
                .missing())
        {
            return Ok(Undefined);
        }
        u.send(u.class("survarium.controls.Transient")?, "closeAll", &[])?;
        u.send(
            u.get(u.class("survarium.rooms.RoomsWindow")?, "me")?,
            "newRoomWithBots",
            &[],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TOURNAMENT_SELECTED", u.text("tournamentSelected"))?;
        u.set(
            this,
            "TOURNAMENT_DESELECTED",
            u.text("tournamentDeselected"),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_enabled", Flag(true))?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "stop", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "configUI")?,
            ],
        )?;
        Ok(Undefined)
    }
}
