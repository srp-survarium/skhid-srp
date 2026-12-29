use super::*;

pub mod card_window {
    use super::*;
    pub const CARD_WINDOW: Panel = Panel {
        name: "survarium.rooms.CardWindow",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("GAP", Kind::Int),
            Field("PAD", Kind::Int),
            Field("TITLE_H", Kind::Int),
            Field("NAME_TOP", Kind::Int),
            Field("_open", Kind::Reference),
            Method("gameFont", game_font),
            Method("closeOpen", close_open),
        ],
        instance: &[
            Field("_cardW", Kind::Int),
            Field("_cardH", Kind::Int),
            Field("_bandH", Kind::Int),
            Field("_nameSize", Kind::Int),
            Field("_look", Kind::Reference),
            Field("_title", Kind::Reference),
            Field("_titleText", Kind::String),
            Field("_frames", Kind::Reference),
            Field("_names", Kind::Reference),
            Field("_marked", Kind::Int),
            Method("build", build),
            Read("count", get_count),
            Method("setTitle", set_title),
            Method("setLabel", set_label),
            Method("mark", mark),
            Method("redrawCard", redraw_card),
            Method("pressed", pressed),
            Read("isOpen", get_is_open),
            Method("toggle", toggle),
            Method("close", close),
            Method("shown", shown),
            Method("onCard", on_card),
        ],
        start: Some(init_shared),
        create: Some(build_2),
    };

    fn game_font(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        let tab_class = u.cast(
            u.builtin(Builtin::Definition, &[u.text("ButtonChatTabBottom")])?,
            u.class("Class")?,
        );
        let sample = u.construct(tab_class, &[])?;
        let tab_text = u.cast(u.at(sample, u.text("textField"))?, u.class("TextField")?);
        Ok(if !tab_text.missing() {
            u.send(tab_text, "getTextFormat", &[])?
        } else {
            u.construct(u.class("TextFormat")?, &[])?
        })
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pictures = Value::arg(args, 0);
        let mut columns = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut row: Value;
        let mut in_row: Value;
        let mut cell: Value;
        let mut shade: Value;
        let mut frame: Value;

        while u.compare(
            u.get(this, "numChildren")?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(this, "removeChildAt", &[Number(0.0)])?;
        }
        u.set(this, "_frames", u.list(&[]))?;
        u.set(this, "_names", u.list(&[]))?;
        u.send(u.path(this, &["_look", "presses"])?, "clear", &[])?;
        let count = Number(f64::from(u.int(u.get(pictures, "length")?)));
        columns = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[Number(1.0), columns],
        )?)));
        let rows = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number((u.number(count)) / (u.number(columns)))],
                )?,
            ],
        )?)));
        let w = Number(u.number(u.add(&[
            Number((u.number(u.get(u.class("survarium.rooms.CardWindow")?, "PAD")?)) * (2.0)),
            Number((u.number(u.get(this, "_cardW")?)) * (u.number(columns))),
            Number(
                (u.number(u.get(u.class("survarium.rooms.CardWindow")?, "GAP")?))
                    * ((u.number(columns)) - (1.0)),
            ),
        ])));
        let h = Number(u.number(u.add(&[
            u.get(u.class("survarium.rooms.CardWindow")?, "TITLE_H")?,
            Number((u.number(u.get(this, "_cardH")?)) * (u.number(rows))),
            Number(
                (u.number(u.get(u.class("survarium.rooms.CardWindow")?, "GAP")?))
                    * ((u.number(rows)) - (1.0)),
            ),
            u.get(u.class("survarium.rooms.CardWindow")?, "PAD")?,
        ])));
        u.send(u.get(this, "graphics")?, "clear", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[Number(922132.0), Number(0.96)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(3818056.0)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.set(
            this,
            "_title",
            u.send(
                u.get(this, "_look")?,
                "text",
                &[
                    this,
                    u.get(this, "_titleText")?,
                    u.get(u.class("survarium.rooms.CardWindow")?, "PAD")?,
                    Number(14.0),
                    Number(
                        (u.number(w))
                            - ((u.number(u.get(u.class("survarium.rooms.CardWindow")?, "PAD")?))
                                * (2.0)),
                    ),
                    Number(16.0),
                    Number(15265522.0),
                ],
            )?,
        )?;
        let mut i = Number(0.0);
        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            row = Number(f64::from(u.int(Number(f64::from(
                u.int(Number((u.number(i)) / (u.number(columns)))),
            )))));
            in_row = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "min",
                &[
                    columns,
                    Number((u.number(count)) - ((u.number(row)) * (u.number(columns)))),
                ],
            )?)));
            cell = u.construct(u.class("Sprite")?, &[])?;
            u.set(
                cell,
                "x",
                u.add(&[
                    u.get(u.class("survarium.rooms.CardWindow")?, "PAD")?,
                    u.send(
                        u.class("Math")?,
                        "round",
                        &[Number(
                            (((u.number(columns)) - (u.number(in_row)))
                                * (u.number(u.plus(
                                    u.get(this, "_cardW")?,
                                    u.get(u.class("survarium.rooms.CardWindow")?, "GAP")?,
                                ))))
                                / (2.0),
                        )],
                    )?,
                    Number(
                        ((u.number(i)) % (u.number(columns)))
                            * (u.number(u.plus(
                                u.get(this, "_cardW")?,
                                u.get(u.class("survarium.rooms.CardWindow")?, "GAP")?,
                            ))),
                    ),
                ]),
            )?;
            u.set(
                cell,
                "y",
                u.plus(
                    u.get(u.class("survarium.rooms.CardWindow")?, "TITLE_H")?,
                    Number(
                        (u.number(row))
                            * (u.number(u.plus(
                                u.get(this, "_cardH")?,
                                u.get(u.class("survarium.rooms.CardWindow")?, "GAP")?,
                            ))),
                    ),
                ),
            )?;
            u.send(
                cell,
                "addChild",
                &[u.cast(u.at(pictures, i)?, u.class("DisplayObject")?)],
            )?;
            shade = u.construct(u.class("Shape")?, &[])?;
            u.send(
                u.get(shade, "graphics")?,
                "beginFill",
                &[Number(0.0), Number(0.01)],
            )?;
            u.send(
                u.get(shade, "graphics")?,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.get(this, "_cardW")?,
                    u.get(this, "_cardH")?,
                ],
            )?;
            u.send(u.get(shade, "graphics")?, "endFill", &[])?;
            u.send(
                u.get(shade, "graphics")?,
                "beginFill",
                &[Number(0.0), Number(0.62)],
            )?;
            u.send(
                u.get(shade, "graphics")?,
                "drawRect",
                &[
                    Number(0.0),
                    Number((u.number(u.get(this, "_cardH")?)) - (u.number(u.get(this, "_bandH")?))),
                    u.get(this, "_cardW")?,
                    u.get(this, "_bandH")?,
                ],
            )?;
            u.send(u.get(shade, "graphics")?, "endFill", &[])?;
            u.send(cell, "addChild", &[shade])?;
            frame = u.construct(u.class("Shape")?, &[])?;
            u.send(cell, "addChild", &[frame])?;
            u.send(u.get(this, "_frames")?, "push", &[frame])?;
            u.send(
                u.get(this, "_names")?,
                "push",
                &[u.send(
                    u.get(this, "_look")?,
                    "text",
                    &[
                        cell,
                        u.text(""),
                        Number(12.0),
                        u.plus(
                            Number(
                                (u.number(u.get(this, "_cardH")?))
                                    - (u.number(u.get(this, "_bandH")?)),
                            ),
                            u.get(u.class("survarium.rooms.CardWindow")?, "NAME_TOP")?,
                        ),
                        Number((u.number(u.get(this, "_cardW")?)) - (24.0)),
                        u.get(this, "_nameSize")?,
                        Number(16777215.0),
                    ],
                )?],
            )?;
            u.set(cell, "name", u.string(i))?;
            u.send(
                u.path(this, &["_look", "presses"])?,
                "add",
                &[cell, u.get(this, "onCard")?],
            )?;
            u.send(this, "addChild", &[cell])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "redrawCard", &[])?;
        Ok(Undefined)
    }

    fn get_count(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_frames", "length"])?),
        )))
    }

    fn set_title(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_titleText", text)?;
        if !u.get(this, "_title")?.missing() {
            u.set(u.get(this, "_title")?, "text", text)?;
        }
        Ok(Undefined)
    }

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let card = Number(f64::from(u.int(Value::arg(args, 0))));
        let text = u.coerce(Value::arg(args, 1), Kind::String);
        if (u.compare(card, Number(0.0), Comparison::GreaterEqual))
            && (u.compare(card, u.path(this, &["_names", "length"])?, Comparison::Less))
        {
            u.set(
                u.cast(u.at(u.get(this, "_names")?, card)?, u.class("TextField")?),
                "text",
                text,
            )?;
        }
        Ok(Undefined)
    }

    fn mark(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let card = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "_marked", card)?;
        u.send(this, "redrawCard", &[])?;
        Ok(Undefined)
    }

    fn redraw_card(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut mine: Value;
        let mut frame: Value;
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_frames", "length"])?, Comparison::Less) {
            u.iteration()?;
            mine = Flag(u.equals(i, u.get(this, "_marked")?));
            frame = u.at(u.get(this, "_frames")?, i)?;
            u.send(u.get(frame, "graphics")?, "clear", &[])?;
            u.send(
                u.get(frame, "graphics")?,
                "lineStyle",
                &[
                    if u.truth(mine) {
                        Number(3.0)
                    } else {
                        Number(1.0)
                    },
                    if u.truth(mine) {
                        Number(14722638.0)
                    } else {
                        Number(2503228.0)
                    },
                ],
            )?;
            u.send(
                u.get(frame, "graphics")?,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.get(this, "_cardW")?,
                    u.get(this, "_cardH")?,
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn pressed(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_is_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "parent")?.missing()))
    }

    fn toggle(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let host = Value::arg(args, 0);
        if u.truth(u.get(this, "isOpen")?) {
            u.send(this, "close", &[])?;
            return Ok(Undefined);
        }
        u.send(u.class("survarium.rooms.CardWindow")?, "closeOpen", &[])?;
        if !u.get(host, "stage")?.missing() {
            u.set(
                this,
                "x",
                Number(f64::from(u.int(Number(
                    (((u.number(u.path(host, &["stage", "stageWidth"])?))
                        / (u.number(u.get(host, "scaleX")?)))
                        - (u.number(u.get(this, "width")?)))
                        / (2.0),
                )))),
            )?;
            u.set(
                this,
                "y",
                Number(f64::from(u.int(Number(
                    (((u.number(u.path(host, &["stage", "stageHeight"])?))
                        / (u.number(u.get(host, "scaleY")?)))
                        - (u.number(u.get(this, "height")?)))
                        / (2.0),
                )))),
            )?;
        }
        u.send(host, "addChild", &[this])?;
        u.set(u.class("survarium.rooms.CardWindow")?, "_open", this)?;
        u.send(
            u.class("survarium.controls.Modals")?,
            "open",
            &[
                this,
                Number(0.0),
                u.get(this, "close")?,
                u.get(this, "shown")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn close_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "_open")?.missing() {
            u.send(u.get(this, "_open")?, "close", &[])?;
        }
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(
            u.get(u.class("survarium.rooms.CardWindow")?, "_open")?,
            this,
        ) {
            u.set(u.class("survarium.rooms.CardWindow")?, "_open", Null)?;
        }
        if !u.get(this, "parent")?.missing() {
            u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        }
        u.send(u.class("survarium.controls.Modals")?, "leave", &[this])?;
        Ok(Undefined)
    }

    fn shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "parent")?.missing()))
    }

    fn on_card(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let card = Value::arg(args, 0);
        u.send(u.class("survarium.rooms.RoomsLook")?, "clickSound", &[])?;
        u.send(
            this,
            "pressed",
            &[Number(f64::from(u.int(u.get(card, "name")?)))],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GAP", Number(14.0))?;
        u.set(this, "PAD", Number(16.0))?;
        u.set(this, "TITLE_H", Number(44.0))?;
        u.set(this, "NAME_TOP", Number(4.0))?;
        Ok(Undefined)
    }

    fn build_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let card_w = Number(f64::from(u.int(Value::arg(args, 0))));
        let card_h = Number(f64::from(u.int(Value::arg(args, 1))));
        let band_h = Number(f64::from(u.int(Value::arg(args, 2))));
        let name_size = Number(f64::from(u.int(Value::arg(args, 3))));

        u.set(this, "_titleText", u.text(""))?;
        u.set(this, "_frames", u.list(&[]))?;
        u.set(this, "_names", u.list(&[]))?;
        u.set(this, "_marked", Number(-1.0))?;
        u.base_init(this, "Sprite", &[])?;
        let font = u.send(u.class("survarium.rooms.CardWindow")?, "gameFont", &[])?;
        u.set(
            this,
            "_look",
            u.construct(
                u.class("survarium.rooms.RoomsLook")?,
                &[this, this, u.get(font, "font")?, u.get(font, "bold")?],
            )?,
        )?;
        u.set(this, "_cardW", card_w)?;
        u.set(this, "_cardH", card_h)?;
        u.set(this, "_bandH", band_h)?;
        u.set(this, "_nameSize", name_size)?;
        Ok(Undefined)
    }
}

pub mod letters {
    use super::*;
    pub const LETTERS: Panel = Panel {
        name: "survarium.rooms.Letters",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("TOP_TO_FOOT", Kind::Number),
            Field("CAPITAL", Kind::Number),
            Field("GUTTER", Kind::Number),
            Method("onMiddle", on_middle),
            Method("onFoot", on_foot),
            Method("middleOf", middle_of),
            Method("footOf", foot_of),
            Method("sizeOf", size_of),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn on_middle(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let middle = Number(u.number(Value::arg(args, 1)));
        {
            let target_obj = field;
            u.set(
                target_obj,
                "y",
                u.plus(
                    u.get(target_obj, "y")?,
                    Number((u.number(middle)) - (u.number(u.send(this, "middleOf", &[field])?))),
                ),
            )?
        };
        Ok(Undefined)
    }

    fn on_foot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let foot = Number(u.number(Value::arg(args, 1)));
        {
            let target_obj = field;
            u.set(
                target_obj,
                "y",
                u.plus(
                    u.get(target_obj, "y")?,
                    Number((u.number(foot)) - (u.number(u.send(this, "footOf", &[field])?))),
                ),
            )?
        };
        Ok(Undefined)
    }

    fn middle_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        Ok(Number(
            (u.number(u.send(this, "footOf", &[field])?))
                - (((u.number(u.get(this, "CAPITAL")?))
                    * (u.number(u.send(this, "sizeOf", &[field])?)))
                    / (2.0)),
        ))
    }

    fn foot_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        Ok(Number(u.number(u.add(&[
            u.get(field, "y")?,
            u.get(this, "GUTTER")?,
            Number(
                (u.number(u.get(this, "TOP_TO_FOOT")?))
                    * (u.number(u.send(this, "sizeOf", &[field])?)),
            ),
        ]))))
    }

    fn size_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        Ok(Number(u.number(u.get(
            if !u.equals(u.get(field, "text")?, u.text("")) {
                u.send(field, "getTextFormat", &[])?
            } else {
                u.get(field, "defaultTextFormat")?
            },
            "size",
        )?)))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TOP_TO_FOOT", Number(0.952))?;
        u.set(this, "CAPITAL", Number(0.635))?;
        u.set(this, "GUTTER", Number(2.0))?;
        Ok(Undefined)
    }
}

pub mod map_pictures {
    use super::*;
    pub const MAP_PICTURES: Panel = Panel {
        name: "survarium.rooms.MapPictures",
        base: "Object",
        interfaces: &[],
        shared: &[
            Method("loading", loading),
            Method("tile", tile),
            Method("map", map),
            Method("loadingName", loading_name),
        ],
        instance: &[],
        start: None,
        create: None,
    };

    fn loading(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));

        let name = u.coerce(u.send(this, "loadingName", &[id])?, Kind::String);
        Ok(if !name.missing() {
            u.cast(u.builtin(Builtin::Definition, &[name])?, u.class("Class")?)
        } else {
            Null
        })
    }

    fn tile(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let level = Number(f64::from(u.int(Value::arg(args, 0))));
        let weather = Number(f64::from(u.int(Value::arg(args, 1))));

        let row = u.send(this, "map", &[level, weather])?;
        let name = u.coerce(
            if !row.missing() {
                u.send(
                    this,
                    "loadingName",
                    &[Number(f64::from(u.int(u.get(row, "loading")?)))],
                )?
            } else {
                Null
            },
            Kind::String,
        );
        if name.missing() {
            return Err(Fault::Rejected);
        }
        Ok(u.cast(
            u.builtin(Builtin::Definition, &[u.plus(name, u.text("Tile"))])?,
            u.class("Class")?,
        ))
    }

    fn map(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let level = Number(f64::from(u.int(Value::arg(args, 0))));
        let weather = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut row: Value;
        {
            let iteration_values = u.get(u.class("survarium.rooms.Maps")?, "maps")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if (u.equals(u.get(row, "level")?, level))
                    && ((u.equals(weather, Number(0.0)))
                        || (u.equals(u.get(row, "weather")?, weather)))
                {
                    return Ok(row);
                }
            }
        }
        Ok(Null)
    }

    fn loading_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut row: Value;
        {
            let iteration_values =
                u.get(u.class("survarium.rooms.LoadingPictures")?, "PICTURES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if u.equals(u.get(row, "id")?, id) {
                    return Ok(u.coerce(u.get(row, "name")?, Kind::String));
                }
            }
        }
        Ok(Null)
    }
}

pub mod presses {
    use super::*;
    pub const PRESSES: Panel = Panel {
        name: "survarium.rooms.Presses",
        base: "Object",
        interfaces: &[],
        shared: &[
            Method("holds", holds),
            Method("click", click),
            Method("isLeft", is_left),
        ],
        instance: &[
            Field("_content", Kind::Reference),
            Field("_controls", Kind::Reference),
            Field("_rows", Kind::Reference),
            Field("_rowsShown", Kind::Reference),
            Field("_acted", Kind::Boolean),
            Method("add", add),
            Method("addButton", add_button),
            Method("showRowsIn", show_rows_in),
            Method("clear", clear),
            Method("controlOf", control_of),
            Method("isAt", is_at),
            Method("onDown", on_down),
            Method("onClickFirst", on_click_first),
            Method("pressedBy", pressed_by),
        ],
        start: None,
        create: Some(build),
    };

    fn add(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let act = Value::arg(args, 1);

        let drawn = u.cast(control, u.class("Sprite")?);
        if !drawn.missing() {
            u.set(drawn, "buttonMode", Flag(true))?;
            u.set(drawn, "mouseChildren", Flag(false))?;
        }
        u.send(
            u.get(this, "_controls")?,
            "push",
            &[u.record(&[("control", control), ("act", act)])],
        )?;
        Ok(Undefined)
    }

    fn add_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        u.send(
            u.get(this, "_controls")?,
            "push",
            &[u.record(&[
                ("control", button),
                ("act", u.get(u.class("survarium.rooms.Presses")?, "click")?),
            ])],
        )?;
        Ok(Undefined)
    }

    fn show_rows_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);
        let shown = Value::arg(args, 1);
        u.set(this, "_rows", rows)?;
        u.set(this, "_rowsShown", shown)?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_controls", u.list(&[]))?;
        u.set(this, "_rows", Null)?;
        Ok(Undefined)
    }

    fn control_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let pressed = u.send(this, "pressedBy", &[e])?;
        Ok(if !pressed.missing() {
            u.get(pressed, "control")?
        } else {
            Null
        })
    }

    fn is_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let e = Value::arg(args, 1);
        if ((u.get(control, "stage")?.missing()) || (!(u.truth(u.get(control, "visible")?))))
            || (!(u.truth(u.send(
                control,
                "hitTestPoint",
                &[u.get(e, "stageX")?, u.get(e, "stageY")?, Flag(false)],
            )?)))
        {
            return Ok(Flag(false));
        }
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.get(this, "_rows")?.missing());
                if u.truth(test) {
                    test
                } else {
                    Flag(
                        !(u.truth(u.send(
                            u.class("survarium.rooms.Presses")?,
                            "holds",
                            &[u.get(this, "_rows")?, control],
                        )?)),
                    )
                }
            };
            if u.truth(test) {
                test
            } else {
                u.send(
                    u.get(this, "_rowsShown")?,
                    "containsPoint",
                    &[u.send(
                        u.get(this, "_content")?,
                        "globalToLocal",
                        &[u.construct(
                            u.class("Point")?,
                            &[u.get(e, "stageX")?, u.get(e, "stageY")?],
                        )?],
                    )?],
                )?
            }
        })))
    }

    fn on_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        u.set(this, "_acted", Flag(false))?;
        if !(u.truth(u.send(u.class("survarium.rooms.Presses")?, "isLeft", &[e])?)) {
            return Ok(Undefined);
        }
        let pressed = u.send(this, "pressedBy", &[e])?;
        if (pressed.missing())
            || ((u.is(
                u.get(pressed, "control")?,
                u.class("scaleform.clik.controls.Button")?,
            )) && (u.truth(u.send(
                u.class("survarium.rooms.Presses")?,
                "holds",
                &[
                    u.get(pressed, "control")?,
                    u.cast(u.get(e, "target")?, u.class("DisplayObject")?),
                ],
            )?)))
        {
            return Ok(Undefined);
        }
        u.set(this, "_acted", Flag(true))?;
        u.send(pressed, "act", &[u.get(pressed, "control")?])?;
        Ok(Undefined)
    }

    fn on_click_first(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if (u.truth(u.get(this, "_acted")?))
            && (u.truth(u.send(u.class("survarium.rooms.Presses")?, "isLeft", &[e])?))
        {
            u.send(e, "stopImmediatePropagation", &[])?;
        }
        Ok(Undefined)
    }

    fn pressed_by(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mut each: Value;
        let mut under = Null;
        {
            let iteration_values = u.get(this, "_controls")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                each = u.at(iteration_values, key_of)?;
                if u.truth(u.send(
                    u.class("survarium.rooms.Presses")?,
                    "holds",
                    &[
                        u.get(each, "control")?,
                        u.cast(u.get(e, "target")?, u.class("DisplayObject")?),
                    ],
                )?) {
                    return Ok(each);
                }
                if u.truth(u.send(this, "isAt", &[u.get(each, "control")?, e])?) {
                    under = each;
                }
            }
        }
        Ok(under)
    }

    fn holds(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        let inside = Value::arg(args, 1);

        let parts = u.cast(control, u.class("DisplayObjectContainer")?);
        Ok(Flag(u.truth({
            let test = Flag(u.equals(control, inside));
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(!parts.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        u.send(parts, "contains", &[inside])?
                    }
                }
            }
        })))
    }

    fn click(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let button = Value::arg(args, 0);
        if !(u.truth(u.get(button, "enabled")?)) {
            return Ok(Undefined);
        }
        u.send(u.class("survarium.rooms.RoomsLook")?, "clickSound", &[])?;
        u.send(
            button,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ButtonEvent")?,
                &[u.text("buttonClick")],
            )?],
        )?;
        Ok(Undefined)
    }

    fn is_left(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let ex = u.cast(e, u.class("scaleform.gfx.MouseEventEx")?);
        Ok(Flag(u.truth({
            let test = Flag(ex.missing());
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(ex, "buttonIdx")?, Number(0.0)))
            }
        })))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        u.set(this, "_controls", u.list(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "_content", content)?;
        u.send(
            content,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onDown")?,
            ],
        )?;
        u.send(
            content,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onClickFirst")?,
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod room_layers {
    use super::*;
    pub const ROOM_LAYERS: Panel = Panel {
        name: "survarium.rooms.RoomLayers",
        base: "Object",
        interfaces: &[],
        shared: &[Method("belowResults", below_results)],
        instance: &[],
        start: None,
        create: None,
    };

    fn below_results(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        let results = Value::arg(args, 1);
        let dimmer = Value::arg(args, 2);

        let parent = u.get(room, "parent")?;
        if (((parent.missing()) || (results.missing())) || (!(u.truth(u.get(results, "visible")?))))
            || (!u.equals(u.get(results, "parent")?, parent))
        {
            return Ok(Undefined);
        }
        let ceiling = if (!dimmer.missing()) && (u.equals(u.get(dimmer, "parent")?, parent)) {
            dimmer
        } else {
            results
        };
        if u.compare(
            u.send(parent, "getChildIndex", &[room])?,
            u.send(parent, "getChildIndex", &[ceiling])?,
            Comparison::Greater,
        ) {
            u.send(
                parent,
                "setChildIndex",
                &[room, u.send(parent, "getChildIndex", &[ceiling])?],
            )?;
        }
        Ok(Undefined)
    }
}

pub mod rooms_create {
    use super::*;
    pub const ROOMS_CREATE: Panel = Panel {
        name: "survarium.rooms.RoomsCreate",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("FORM_W", Kind::Number),
            Field("MARGIN", Kind::Number),
            Field("FORM_ROW_W", Kind::Number),
            Field("BOXES_W", Kind::Number),
            Field("FORM_TOP", Kind::Number),
            Field("PART_GAP", Kind::Number),
            Field("UNDER_HEAD", Kind::Number),
            Field("UNDER_BUTTONS", Kind::Number),
            Field("CHOICE_H", Kind::Int),
            Field("MODE_H", Kind::Int),
            Field("MODE_PRESS_H", Kind::Int),
            Field("PIC_W", Kind::Int),
            Field("PIC_H", Kind::Int),
            Field("PIC_GAP", Kind::Int),
            Field("ONLY_W", Kind::Int),
            Field("ONLY_H", Kind::Int),
            Field("ROW_LEAST", Kind::Int),
            Field("MAPS_TOP", Kind::Number),
            Field("WEATHER_H", Kind::Int),
            Field("COLUMNS", Kind::Reference),
            Field("VERSION_X", Kind::Int),
            Field("VERSION_W", Kind::Int),
            Field("VERSION_H", Kind::Int),
            Field("VERSION_ROW_H", Kind::Int),
            Field("RAIN", Kind::Int),
            Field("BEFORE_RAIN", Kind::Int),
            Field("VOTE_CARDS", Kind::Int),
            Field("ANY_VERSION", Kind::Int),
            Field("NO_BOTS", Kind::Int),
            Method("copy", copy),
            Method("framed", framed),
            Method("columnOf", column_of),
        ],
        instance: &[
            Field("win", Kind::Reference),
            Field("look", Kind::Reference),
            Field("_off", Kind::Reference),
            Field("_modesOff", Kind::Reference),
            Field("_making", Kind::Reference),
            Field("_makePin", Kind::Reference),
            Field("_makePinText", Kind::String),
            Field("_botSize", Kind::Int),
            Field("_waitsPool", Kind::Boolean),
            Field("_version", Kind::Int),
            Field("_versionsOpen", Kind::Boolean),
            Field("_versionsBox", Kind::Reference),
            Field("_versionsList", Kind::Reference),
            Field("_playAtOnce", Kind::Boolean),
            Field("_makeButtons", Kind::Reference),
            Field("_missing", Kind::Reference),
            Method("onNew", on_new),
            Method("onNewWithBots", on_new_with_bots),
            Method("open", open),
            Method("start", start),
            Method("formOf", form_of),
            Method("kept", kept),
            Method("made", made),
            Method("notMade", not_made),
            Method("onBack", on_back),
            Method("render", render),
            Method("renderForm", render_form),
            Method("renderBots", render_bots),
            Method("renderPin", render_pin),
            Method("renderModes", render_modes),
            Method("caption", caption),
            Method("allAndNone", all_and_none),
            Method("botsName", bots_name),
            Method("choice", choice),
            Method("modeRow", mode_row),
            Method("onlyButton", only_button),
            Method("roomVersion", room_version),
            Method("versions", versions),
            Method("versionRow", version_row),
            Method("versionsList", versions_list),
            Method("onVersions", on_versions),
            Method("onVersion", on_version),
            Method("showVersions", show_versions),
            Method("onAnyPress", on_any_press),
            Method("pressed", pressed),
            Method("onBots", on_bots),
            Method("onMode", on_mode),
            Method("onOnlyMode", on_only_mode),
            Method("onAllModes", on_all_modes),
            Method("renderFoot", render_foot),
            Method("showMissing", show_missing),
            Method("missing", missing),
            Method("onPinChange", on_pin_change),
            Method("renderMaps", render_maps),
            Method("weatherHead", weather_head),
            Method("weatherAllOn", weather_all_on),
            Method("mapRows", map_rows),
            Method("mapRow", map_row),
            Method("picture", picture),
            Method("onMapRow", on_map_row),
            Method("onOnlyMap", on_only_map),
            Method("onWeather", on_weather),
            Method("onAllMaps", on_all_maps),
            Method("onTile", on_tile),
            Method("modeHasBots", mode_has_bots),
            Method("modeUsable", mode_usable),
            Method("modeOn", mode_on),
            Method("entryUsable", entry_usable),
            Method("poolModes", pool_modes),
            Method("poolTiles", pool_tiles),
            Method("poolCame", pool_came),
            Method("defaultPool", default_pool),
            Method("pinFits", pin_fits),
            Method("poolChosen", pool_chosen),
            Method("chosen", chosen),
            Method("onCreate", on_create),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn on_new(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "mayCreate",
            &[],
        )?)) {
            return Ok(Undefined);
        }
        u.send(this, "open", &[])?;
        u.send(this, "start", &[u.path(this, &["win", "_form"])?])?;
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn on_new_with_bots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "mayCreate",
            &[],
        )?)) {
            return Ok(Undefined);
        }
        u.send(this, "open", &[])?;
        u.send(
            this,
            "start",
            &[
                if (!u.path(this, &["win", "_form"])?.missing())
                    && (!u.equals(
                        u.path(this, &["win", "_form", "botSize"])?,
                        u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
                    ))
                {
                    u.path(this, &["win", "_form"])?
                } else {
                    Null
                },
            ],
        )?;
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "win")?, "_openedByPlayAt", Number(0.0))?;
        u.send(this, "showVersions", &[Flag(false)])?;
        u.set(u.get(this, "win")?, "_view", u.text("create"))?;
        u.set(u.get(this, "win")?, "_code", Number(0.0))?;
        u.set(u.get(this, "look")?, "_scrollPx", Number(0.0))?;
        u.set(
            this,
            "_waitsPool",
            Flag(!(u.truth(u.send(u.get(this, "win")?, "poolIn", &[])?))),
        )?;
        Ok(Undefined)
    }

    fn start(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let form = Value::arg(args, 0);
        if form.missing() {
            u.set(this, "_modesOff", u.record(&[]))?;
            u.set(this, "_makePinText", u.text(""))?;
            u.set(
                this,
                "_botSize",
                u.send(u.get(this, "win")?, "botSize", &[])?,
            )?;
            u.set(
                this,
                "_version",
                u.get(u.class("survarium.rooms.RoomsCreate")?, "ANY_VERSION")?,
            )?;
            u.send(this, "defaultPool", &[])?;
            return Ok(Undefined);
        }
        u.set(this, "_botSize", u.get(form, "botSize")?)?;
        u.set(this, "_version", u.get(form, "version")?)?;
        u.set(
            this,
            "_off",
            u.send(
                u.class("survarium.rooms.RoomsCreate")?,
                "copy",
                &[u.get(form, "off")?],
            )?,
        )?;
        u.set(
            this,
            "_modesOff",
            u.send(
                u.class("survarium.rooms.RoomsCreate")?,
                "copy",
                &[u.get(form, "modesOff")?],
            )?,
        )?;
        u.set(this, "_makePinText", u.get(form, "pin")?)?;
        Ok(Undefined)
    }

    fn copy(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let set = Value::arg(args, 0);

        let mut key: Value;
        let out = u.record(&[]);
        {
            let iteration_values = set;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                u.put(out, key, u.at(set, key)?)?;
            }
        }
        Ok(out)
    }

    fn form_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let head = Value::arg(args, 0);
        let bits = Value::arg(args, 1);

        let modes: Value;
        let mut m: Value;

        let mut p: Value;

        let mut key: Value;

        let mut known: Value;
        let mut pin = u.coerce(
            if u.compare(u.get(head, "length")?, Number(8.0), Comparison::Greater) {
                u.string(u.at(head, Number(8.0))?)
            } else {
                u.text("")
            },
            Kind::String,
        );
        if !(u.truth(u.send(u.pattern("^[0-9]{4}$", "")?, "test", &[pin])?)) {
            pin = u.text("");
        }
        let modes_off = u.record(&[]);
        if (u.compare(u.get(head, "length")?, Number(7.0), Comparison::Greater))
            && (!u.equals(u.at(head, Number(7.0))?, u.text("")))
        {
            modes = u.send(u.string(u.at(head, Number(7.0))?), "split", &[u.text(",")])?;
            m = Number(0.0);
            while u.compare(m, u.get(modes, "length")?, Comparison::Less) {
                u.iteration()?;
                u.put(
                    modes_off,
                    u.string(Number(f64::from(u.int(u.at(modes, m)?)))),
                    Flag(true),
                )?;
                m = Number(f64::from(u.int(Number((u.number(m)) + 1.0))));
            }
        }
        let on = u.record(&[]);
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_pool", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            p = u.at(u.path(this, &["win", "_pool"])?, i)?;
            if u.truth(u.send(
                u.class("survarium.rooms.RoomsWire")?,
                "bitIn",
                &[bits, u.get(p, "index")?],
            )?) {
                u.put(
                    on,
                    u.add(&[u.get(p, "level")?, u.text("_"), u.get(p, "weather")?]),
                    Flag(true),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let off = u.record(&[]);
        i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_pool", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            key = u.coerce(
                u.add(&[
                    u.get(u.at(u.path(this, &["win", "_pool"])?, i)?, "level")?,
                    u.text("_"),
                    u.get(u.at(u.path(this, &["win", "_pool"])?, i)?, "weather")?,
                ]),
                Kind::String,
            );
            if !u.equals(u.at(on, key)?, Flag(true)) {
                u.put(off, key, Flag(true))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let mut size = Number(f64::from(u.int(
            if u.compare(u.get(head, "length")?, Number(9.0), Comparison::Greater) {
                Number(f64::from(u.int(u.at(head, Number(9.0))?)))
            } else {
                u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?
            },
        )));
        if (!u.equals(u.at(head, Number(2.0))?, u.text("1")))
            || ((!u.equals(
                size,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
            )) && (u.compare(
                u.send(
                    u.send(u.get(this, "win")?, "botSizes", &[])?,
                    "indexOf",
                    &[size],
                )?,
                Number(0.0),
                Comparison::Less,
            )))
        {
            size = Number(f64::from(u.int(u.send(
                u.get(this, "win")?,
                "botSize",
                &[],
            )?)));
        }
        let mut version = Number(f64::from(
            u.int(u.get(u.class("survarium.rooms.RoomsCreate")?, "ANY_VERSION")?),
        ));
        {
            let iteration_values = u.send(this, "versions", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                known = u.at(iteration_values, key_of)?;
                if (u.compare(u.get(head, "length")?, Number(10.0), Comparison::Greater))
                    && (u.equals(
                        u.get(known, "mode")?,
                        Number(f64::from(u.int(u.at(head, Number(10.0))?))),
                    ))
                {
                    version = Number(f64::from(u.int(u.get(known, "mode")?)));
                }
            }
        }
        Ok(u.record(&[
            ("modesOff", modes_off),
            ("off", off),
            ("pin", pin),
            ("botSize", size),
            ("version", version),
        ]))
    }

    fn kept(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pin = u.coerce(Value::arg(args, 0), Kind::String);

        let mut p: Value;

        let mut e: Value;
        let mut key: Value;
        let tile_in = u.record(&[]);
        let mode_in = u.record(&[]);
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_pool", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            p = u.at(u.path(this, &["win", "_pool"])?, i)?;
            if !(u.truth(u.send(this, "chosen", &[p])?)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            u.put(
                tile_in,
                u.add(&[u.get(p, "level")?, u.text("_"), u.get(p, "weather")?]),
                Flag(true),
            )?;
            u.put(mode_in, u.string(u.get(p, "mode")?), Flag(true))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let off = u.record(&[]);
        let modes_off = u.record(&[]);
        i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_pool", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            e = u.at(u.path(this, &["win", "_pool"])?, i)?;
            key = u.coerce(
                u.add(&[u.get(e, "level")?, u.text("_"), u.get(e, "weather")?]),
                Kind::String,
            );
            if !u.equals(u.at(tile_in, key)?, Flag(true)) {
                u.put(off, key, Flag(true))?;
            }
            if !u.equals(u.at(mode_in, u.string(u.get(e, "mode")?))?, Flag(true)) {
                u.put(modes_off, u.string(u.get(e, "mode")?), Flag(true))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(u.record(&[
            ("modesOff", modes_off),
            ("off", off),
            ("pin", pin),
            ("botSize", u.get(this, "_botSize")?),
            ("version", u.send(this, "roomVersion", &[])?),
        ]))
    }

    fn made(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "_making")?.missing() {
            u.set(u.get(this, "win")?, "_form", u.get(this, "_making")?)?;
        }
        u.set(this, "_making", Null)?;
        if u.truth(u.get(this, "_playAtOnce")?) {
            u.send(
                u.get(this, "win")?,
                "ask",
                &[
                    u.get(u.class("survarium.rooms.RoomsWire")?, "START")?,
                    Number(1.0),
                ],
            )?;
        }
        u.set(this, "_playAtOnce", Flag(false))?;
        Ok(Undefined)
    }

    fn not_made(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_making", Null)?;
        u.set(this, "_playAtOnce", Flag(false))?;
        Ok(Undefined)
    }

    fn on_back(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "win")?, "_view", u.text("list"))?;
        u.set(u.get(this, "win")?, "_code", Number(0.0))?;
        u.set(u.get(this, "look")?, "_scrollPx", Number(0.0))?;
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "renderFoot", &[])?;
        u.send(this, "renderForm", &[])?;
        u.send(this, "renderMaps", &[])?;
        Ok(Undefined)
    }

    fn render_form(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut foot = Number(u.number(u.send(
            this,
            "renderBots",
            &[u.get(u.class("survarium.rooms.RoomsCreate")?, "FORM_TOP")?],
        )?));
        foot = Number(u.number(u.send(
            this,
            "renderPin",
            &[u.plus(
                foot,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "PART_GAP")?,
            )],
        )?));
        u.send(
            this,
            "renderModes",
            &[u.plus(
                foot,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "PART_GAP")?,
            )],
        )?;
        Ok(Undefined)
    }

    fn render_bots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let head = Number(u.number(Value::arg(args, 0)));

        u.send(this, "caption", &[u.text("st_srp_rooms_bots_head"), head])?;
        let top = Number(u.number(u.plus(
            head,
            u.get(u.class("survarium.rooms.RoomsCreate")?, "UNDER_HEAD")?,
        )));
        let sizes = u.send(
            u.list(&[u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?]),
            "concat",
            &[u.send(u.get(this, "win")?, "botSizes", &[])?],
        )?;
        let gap = Number(f64::from(u.int(Number(6.0))));
        let w = Number(f64::from(u.int(Number(f64::from(u.int(Number(
            ((u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "BOXES_W")?))
                - ((u.number(gap)) * ((u.number(u.get(sizes, "length")?)) - (1.0))))
                / (u.number(u.get(sizes, "length")?)),
        )))))));
        let labels = u.list(&[]);
        let mut i = Number(0.0);
        while u.compare(i, u.get(sizes, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                labels,
                "push",
                &[u.send(
                    this,
                    "choice",
                    &[
                        u.plus(
                            u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?,
                            Number((u.number(i)) * (u.number(u.plus(w, gap)))),
                        ),
                        top,
                        w,
                        u.send(this, "botsName", &[u.at(sizes, i)?])?,
                        Flag(u.equals(u.at(sizes, i)?, u.get(this, "_botSize")?)),
                        u.plus(u.text("bots:"), u.at(sizes, i)?),
                        u.get(this, "onBots")?,
                    ],
                )?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "fitAlike",
            &[
                labels,
                Number(11.0),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "CHOICE_H")?)) / (2.0),
                ),
            ],
        )?;
        Ok(Number(u.number(u.plus(
            top,
            u.get(u.class("survarium.rooms.RoomsCreate")?, "CHOICE_H")?,
        ))))
    }

    fn render_pin(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let head = Number(u.number(Value::arg(args, 0)));

        u.send(this, "caption", &[u.text("st_srp_rooms_pin"), head])?;
        let middle = Number(u.number(u.add(&[
            head,
            u.get(u.class("survarium.rooms.RoomsCreate")?, "UNDER_HEAD")?,
            Number((24.0) / (2.0)),
        ])));
        u.set(
            this,
            "_makePin",
            u.send(
                u.get(this, "look")?,
                "input",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?,
                    middle,
                    u.get(this, "_makePinText")?,
                ],
            )?,
        )?;
        u.send(
            u.get(this, "_makePin")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "onPinChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        let x = Number(u.number(u.plus(Number(70.0), Number(12.0))));
        u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "fitName",
            &[
                u.send(
                    u.get(this, "look")?,
                    "rowText",
                    &[
                        u.path(this, &["look", "_content"])?,
                        u.text(""),
                        u.plus(u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?, x),
                        middle,
                        Number(
                            (u.number(
                                u.get(u.class("survarium.rooms.RoomsCreate")?, "FORM_ROW_W")?,
                            )) - (u.number(x)),
                        ),
                        Number(14.0),
                        Number(9675695.0),
                    ],
                )?,
                u.send(
                    u.get(this, "win")?,
                    "say",
                    &[
                        if u.equals(
                            u.get(this, "_botSize")?,
                            u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
                        ) {
                            u.text("st_srp_rooms_pin_hint")
                        } else {
                            u.text("st_srp_rooms_pin_hint_bots")
                        },
                    ],
                )?,
                u.text(""),
            ],
        )?;
        Ok(Number(u.number(u.plus(middle, Number((24.0) / (2.0))))))
    }

    fn render_modes(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let head = Number(u.number(Value::arg(args, 0)));

        u.send(this, "caption", &[u.text("st_srp_rooms_modes"), head])?;
        u.send(
            this,
            "allAndNone",
            &[
                u.plus(
                    u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?,
                    u.get(u.class("survarium.rooms.RoomsCreate")?, "FORM_ROW_W")?,
                ),
                head,
                u.text("modes"),
                u.get(this, "onAllModes")?,
            ],
        )?;
        let mut y = Number(u.number(u.plus(
            head,
            u.get(u.class("survarium.rooms.RoomsCreate")?, "UNDER_BUTTONS")?,
        )));
        let mut versions_y = Number(0.0);
        let offered = u.send(this, "poolModes", &[])?;
        let mut m = Number(0.0);
        while u.compare(m, u.get(offered, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(this, "modeRow", &[u.at(offered, m)?, y])?;
            y = Number(
                u.number(u.plus(y, u.get(u.class("survarium.rooms.RoomsCreate")?, "MODE_H")?)),
            );
            if ((u.equals(u.at(offered, m)?, Number(8.0)))
                && (!u.equals(
                    u.get(this, "_botSize")?,
                    u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
                )))
                && (u.truth(u.send(this, "modeOn", &[u.at(offered, m)?])?))
            {
                u.send(this, "versionRow", &[y])?;
                versions_y = Number(u.number(y));
                y = Number(u.number(u.plus(
                    y,
                    u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_ROW_H")?,
                )));
            }
            m = Number(f64::from(u.int(Number((u.number(m)) + 1.0))));
        }
        if (u.truth(u.get(this, "_versionsOpen")?))
            && (u.compare(versions_y, Number(0.0), Comparison::Greater))
        {
            u.send(this, "versionsList", &[versions_y])?;
        }
        Ok(Undefined)
    }

    fn caption(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        let middle = Number(u.number(Value::arg(args, 1)));
        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                u.path(this, &["look", "_content"])?,
                u.send(
                    u.send(u.get(this, "win")?, "say", &[key])?,
                    "toUpperCase",
                    &[],
                )?,
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?)) - (2.0),
                ),
                middle,
                Number(180.0),
                Number(12.0),
                Number(6254716.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn all_and_none(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let right = Number(u.number(Value::arg(args, 0)));
        let middle = Number(u.number(Value::arg(args, 1)));
        let what = u.coerce(Value::arg(args, 2), Kind::String);
        let act = Value::arg(args, 3);

        let w = Number(f64::from(u.int(Number(84.0))));
        let y = Number((u.number(middle)) - ((32.0) / (2.0)));
        let both = u.list(&[
            u.send(
                u.get(this, "look")?,
                "button",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_all")])?,
                    Number(((u.number(right)) - ((2.0) * (u.number(w)))) - (6.0)),
                    y,
                    w,
                    act,
                    Flag(true),
                ],
            )?,
            u.send(
                u.get(this, "look")?,
                "button",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_nothing")],
                    )?,
                    Number((u.number(right)) - (u.number(w))),
                    y,
                    w,
                    act,
                    Flag(false),
                ],
            )?,
        ]);
        u.set(
            u.at(both, Number(0.0))?,
            "name",
            u.plus(what, u.text(":all")),
        )?;
        u.set(
            u.at(both, Number(1.0))?,
            "name",
            u.plus(what, u.text(":none")),
        )?;
        u.set(
            u.at(both, Number(0.0))?,
            "enabled",
            u.set(
                u.at(both, Number(1.0))?,
                "enabled",
                u.send(u.get(this, "win")?, "poolIn", &[])?,
            )?,
        )?;
        Ok(Undefined)
    }

    fn bots_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            if u.equals(
                size,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
            ) {
                u.send(
                    u.get(this, "win")?,
                    "say",
                    &[u.text("st_srp_rooms_bots_none")],
                )?
            } else {
                u.send(u.class("survarium.rooms.RoomsText")?, "teamSize", &[size])?
            },
            Kind::String,
        ))
    }

    fn choice(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        let w = Number(f64::from(u.int(Value::arg(args, 2))));
        let label = u.coerce(Value::arg(args, 3), Kind::String);
        let on = Flag(u.truth(Value::arg(args, 4)));
        let name = u.coerce(Value::arg(args, 5), Kind::String);
        let act = Value::arg(args, 6);

        let box_ = u.send(
            u.class("survarium.rooms.RoomsCreate")?,
            "framed",
            &[
                x,
                y,
                w,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "CHOICE_H")?,
                if u.truth(on) {
                    Number(14722638.0)
                } else {
                    Number(3819604.0)
                },
                if u.truth(on) {
                    Number(3943440.0)
                } else {
                    Number(988442.0)
                },
            ],
        )?;
        let field = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                box_,
                label,
                Number(2.0),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "CHOICE_H")?)) / (2.0),
                ),
                Number((u.number(w)) - (4.0)),
                Number(16.0),
                if u.truth(on) {
                    Number(16777215.0)
                } else {
                    Number(9675695.0)
                },
                u.text("center"),
            ],
        )?;
        u.send(this, "pressed", &[box_, name, act])?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[box_])?;
        Ok(field)
    }

    fn mode_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0))));
        let y = Number(u.number(Value::arg(args, 1)));

        let usable = Flag(u.truth(u.send(this, "modeUsable", &[mode])?));
        let middle = Number(f64::from(u.int(Number(
            (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "MODE_PRESS_H")?)) / (2.0),
        ))));
        let row = u.construct(u.class("Sprite")?, &[])?;
        u.set(
            row,
            "x",
            u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?,
        )?;
        u.set(row, "y", y)?;
        u.send(
            u.get(row, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.get(row, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "FORM_ROW_W")?))
                        - (60.0),
                ),
                u.get(u.class("survarium.rooms.RoomsCreate")?, "MODE_PRESS_H")?,
            ],
        )?;
        u.send(u.get(row, "graphics")?, "endFill", &[])?;
        u.send(
            row,
            "addChild",
            &[u.send(
                u.get(this, "look")?,
                "box",
                &[u.send(this, "modeOn", &[mode])?, middle],
            )?],
        )?;
        let name = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                row,
                u.send(u.get(this, "win")?, "modeName", &[mode])?,
                Number(28.0),
                middle,
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "FORM_ROW_W")?))
                        - (84.0),
                ),
                Number(16.0),
                Number(15265522.0),
                u.text("left"),
                Number(14.0),
            ],
        )?;
        if ((u.equals(mode, Number(8.0))) && (u.truth(usable)))
            && (!u.equals(
                u.get(this, "_botSize")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
            ))
        {
            u.send(
                u.get(this, "look")?,
                "textBeside",
                &[
                    name,
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[
                            u.text("st_srp_pvb_players"),
                            u.path(this, &["win", "_ffaPlayers"])?,
                        ],
                    )?,
                    u.add(&[Number(28.0), u.get(name, "textWidth")?, Number(14.0)]),
                    Number(140.0),
                    Number(14.0),
                    Number(9675695.0),
                ],
            )?;
        }
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[row])?;
        if !(u.truth(usable)) {
            u.set(row, "alpha", Number(0.35))?;
            return Ok(Undefined);
        }
        u.send(
            this,
            "pressed",
            &[row, u.plus(u.text("mode:"), mode), u.get(this, "onMode")?],
        )?;
        let only = u.send(
            this,
            "onlyButton",
            &[
                Number(
                    (u.number(u.plus(
                        u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?,
                        u.get(u.class("survarium.rooms.RoomsCreate")?, "BOXES_W")?,
                    ))) - (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "ONLY_W")?)),
                ),
                u.plus(y, middle),
                u.plus(u.text("only:"), mode),
                u.get(this, "onOnlyMode")?,
            ],
        )?;
        u.send(
            u.class("survarium.player.ReasonsTip")?,
            "beside",
            &[
                only,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "ONLY_W")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "ONLY_H")?,
                u.send(
                    u.get(this, "win")?,
                    "say",
                    &[u.text("st_srp_rooms_only_tip")],
                )?,
            ],
        )?;
        u.set(only, "mouseChildren", Flag(true))?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[only])?;
        Ok(Undefined)
    }

    fn only_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let middle = Number(u.number(Value::arg(args, 1)));
        let name = u.coerce(Value::arg(args, 2), Kind::String);
        let act = Value::arg(args, 3);

        let only = u.send(
            u.class("survarium.rooms.RoomsCreate")?,
            "framed",
            &[
                x,
                Number(
                    (u.number(middle))
                        - ((u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "ONLY_H")?))
                            / (2.0)),
                ),
                u.get(u.class("survarium.rooms.RoomsCreate")?, "ONLY_W")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "ONLY_H")?,
                Number(3819604.0),
                Number(988442.0),
            ],
        )?;
        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                only,
                u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_only")])?,
                Number(1.0),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "ONLY_H")?)) / (2.0),
                ),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "ONLY_W")?)) - (2.0),
                ),
                Number(13.0),
                Number(9675695.0),
                u.text("center"),
                Number(10.0),
            ],
        )?;
        u.send(this, "pressed", &[only, name, act])?;
        Ok(only)
    }

    fn room_version(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            if (!u.equals(
                u.get(this, "_botSize")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
            )) && (u.truth(u.send(this, "modeOn", &[Number(8.0)])?))
            {
                u.get(this, "_version")?
            } else {
                u.get(u.class("survarium.rooms.RoomsCreate")?, "ANY_VERSION")?
            },
        ))))
    }

    fn versions(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let all = u.list(&[u.record(&[
            (
                "mode",
                u.get(u.class("survarium.rooms.RoomsCreate")?, "ANY_VERSION")?,
            ),
            (
                "name",
                u.send(
                    u.get(this, "win")?,
                    "say",
                    &[u.text("st_srp_rooms_version_any")],
                )?,
            ),
        ])]);
        {
            let iteration_values = u.get(u.class("survarium.rooms.Modes")?, "MODES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if !u.equals(u.get(row, "sides")?, u.text("own")) {
                    continue;
                }
                if u.equals(
                    u.send(u.get(this, "win")?, "modeName", &[u.get(row, "mode")?])?,
                    u.get(
                        u.at(all, Number((u.number(u.get(all, "length")?)) - (1.0)))?,
                        "name",
                    )?,
                ) {
                    u.send(all, "pop", &[])?;
                }
                u.send(
                    all,
                    "push",
                    &[u.record(&[
                        ("mode", u.get(row, "mode")?),
                        (
                            "name",
                            u.send(u.get(this, "win")?, "modeName", &[u.get(row, "mode")?])?,
                        ),
                    ])],
                )?;
            }
        }
        Ok(all)
    }

    fn version_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let y = Number(u.number(Value::arg(args, 0)));

        let mut version: Value;

        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                u.path(this, &["look", "_content"])?,
                u.send(
                    u.get(this, "win")?,
                    "say",
                    &[u.text("st_srp_rooms_version")],
                )?,
                u.plus(
                    u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?,
                    Number(28.0),
                ),
                u.add(&[
                    y,
                    Number(1.0),
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_H")?))
                            / (2.0),
                    ),
                ]),
                Number(
                    ((u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_X")?))
                        - (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?)))
                        - (32.0),
                ),
                Number(14.0),
                Number(9675695.0),
            ],
        )?;
        let mut chosen = u.text("");
        {
            let iteration_values = u.send(this, "versions", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                version = u.at(iteration_values, key_of)?;
                if u.equals(u.get(version, "mode")?, u.get(this, "_version")?) {
                    chosen = u.coerce(u.get(version, "name")?, Kind::String);
                }
            }
        }
        let box_ = u.send(
            u.class("survarium.rooms.RoomsCreate")?,
            "framed",
            &[
                u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_X")?,
                u.plus(y, Number(1.0)),
                u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_W")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_H")?,
                Number(3819604.0),
                Number(461325.0),
            ],
        )?;
        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                box_,
                chosen,
                Number(6.0),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_H")?))
                        / (2.0),
                ),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_W")?))
                        - (26.0),
                ),
                Number(14.0),
                Number(15265522.0),
                u.text("left"),
                Number(12.0),
            ],
        )?;
        u.send(u.get(box_, "graphics")?, "lineStyle", &[])?;
        u.send(
            u.get(box_, "graphics")?,
            "beginFill",
            &[Number(9675695.0), Number(1.0)],
        )?;
        u.send(
            u.get(box_, "graphics")?,
            "moveTo",
            &[
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_W")?))
                        - (18.0),
                ),
                Number(9.0),
            ],
        )?;
        u.send(
            u.get(box_, "graphics")?,
            "lineTo",
            &[
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_W")?))
                        - (8.0),
                ),
                Number(9.0),
            ],
        )?;
        u.send(
            u.get(box_, "graphics")?,
            "lineTo",
            &[
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_W")?))
                        - (13.0),
                ),
                Number(15.0),
            ],
        )?;
        u.send(u.get(box_, "graphics")?, "endFill", &[])?;
        u.send(
            this,
            "pressed",
            &[box_, u.text("versions:open"), u.get(this, "onVersions")?],
        )?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[box_])?;
        u.set(this, "_versionsBox", box_)?;
        Ok(Undefined)
    }

    fn versions_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let y = Number(u.number(Value::arg(args, 0)));

        let mut on: Value;
        let mut row: Value;
        let all = u.send(this, "versions", &[])?;
        let list = u.send(
            u.class("survarium.rooms.RoomsCreate")?,
            "framed",
            &[
                u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_X")?,
                Number(
                    (u.number(u.plus(y, Number(1.0))))
                        - ((u.number(u.get(all, "length")?))
                            * (u.number(
                                u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_H")?,
                            ))),
                ),
                u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_W")?,
                Number(
                    (u.number(u.get(all, "length")?))
                        * (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_H")?)),
                ),
                Number(3819604.0),
                Number(461325.0),
            ],
        )?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(all, "length")?, Comparison::Less) {
            u.iteration()?;
            on = Flag(u.equals(u.get(u.at(all, i)?, "mode")?, u.get(this, "_version")?));
            row = u.construct(u.class("Sprite")?, &[])?;
            u.set(
                row,
                "y",
                Number(
                    (u.number(i))
                        * (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_H")?)),
                ),
            )?;
            u.send(
                u.get(row, "graphics")?,
                "beginFill",
                &[
                    if u.truth(on) {
                        Number(3943440.0)
                    } else {
                        Number(0.0)
                    },
                    if u.truth(on) {
                        Number(1.0)
                    } else {
                        Number(0.01)
                    },
                ],
            )?;
            u.send(
                u.get(row, "graphics")?,
                "drawRect",
                &[
                    Number(1.0),
                    Number(1.0),
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_W")?))
                            - (1.0),
                    ),
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_H")?))
                            - (1.0),
                    ),
                ],
            )?;
            u.send(u.get(row, "graphics")?, "endFill", &[])?;
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    row,
                    u.get(u.at(all, i)?, "name")?,
                    Number(6.0),
                    Number(
                        (u.number(u.plus(
                            Number(1.0),
                            u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_H")?,
                        ))) / (2.0),
                    ),
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "VERSION_W")?))
                            - (12.0),
                    ),
                    Number(14.0),
                    if u.truth(on) {
                        Number(16777215.0)
                    } else {
                        Number(15265522.0)
                    },
                    u.text("left"),
                    Number(12.0),
                ],
            )?;
            u.send(
                this,
                "pressed",
                &[
                    row,
                    u.plus(u.text("version:"), u.get(u.at(all, i)?, "mode")?),
                    u.get(this, "onVersion")?,
                ],
            )?;
            u.send(list, "addChild", &[row])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[list])?;
        u.set(this, "_versionsList", list)?;
        Ok(Undefined)
    }

    fn framed(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        let w = Number(f64::from(u.int(Value::arg(args, 2))));
        let h = Number(f64::from(u.int(Value::arg(args, 3))));
        let edge = Number(f64::from(u.int(Value::arg(args, 4)) as u32));
        let fill = Number(f64::from(u.int(Value::arg(args, 5)) as u32));

        let box_ = u.construct(u.class("Sprite")?, &[])?;
        u.set(box_, "x", x)?;
        u.set(box_, "y", y)?;
        u.send(u.get(box_, "graphics")?, "lineStyle", &[Number(1.0), edge])?;
        u.send(u.get(box_, "graphics")?, "beginFill", &[fill, Number(1.0)])?;
        u.send(
            u.get(box_, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.send(u.get(box_, "graphics")?, "endFill", &[])?;
        Ok(box_)
    }

    fn on_versions(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "showVersions",
            &[Flag(!(u.truth(u.get(this, "_versionsOpen")?)))],
        )?;
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn on_version(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_version", Number(f64::from(u.int(mode))))?;
        u.send(this, "showVersions", &[Flag(false)])?;
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn show_versions(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let open = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_versionsOpen", open)?;
        if u.path(this, &["win", "stage"])?.missing() {
            return Ok(Undefined);
        }
        if u.truth(open) {
            u.send(
                u.path(this, &["win", "stage"])?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onAnyPress")?,
                    Flag(true),
                ],
            )?;
        } else {
            u.send(
                u.path(this, &["win", "stage"])?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onAnyPress")?,
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_any_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let pressed = u.send(u.path(this, &["look", "presses"])?, "controlOf", &[e])?;
        if (!pressed.missing())
            && ((u.equals(pressed, u.get(this, "_versionsBox")?))
                || (u.truth(u.send(u.get(this, "_versionsList")?, "contains", &[pressed])?)))
        {
            return Ok(Undefined);
        }
        if !u.path(this, &["_versionsList", "parent"])?.missing() {
            u.send(
                u.path(this, &["_versionsList", "parent"])?,
                "removeChild",
                &[u.get(this, "_versionsList")?],
            )?;
        }
        u.send(this, "showVersions", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn pressed_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(u.class("survarium.rooms.RoomsLook")?, "clickSound", &[])?;
        u.send(outer, "act", &[u.get(outer, "what")?])?;
        Ok(Undefined)
    }

    fn pressed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("act", Value::arg(args, 2)),
            ("what", Null),
        ]);
        let control = Value::arg(args, 0);
        let name = u.coerce(Value::arg(args, 1), Kind::String);
        u.set(
            scope,
            "what",
            u.send(
                name,
                "substr",
                &[u.plus(u.send(name, "indexOf", &[u.text(":")])?, Number(1.0))],
            )?,
        )?;
        u.set(control, "name", name)?;
        u.send(
            u.path(this, &["look", "presses"])?,
            "add",
            &[control, u.bind(scope, pressed_callback)],
        )?;
        Ok(Undefined)
    }

    fn on_bots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let size = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_botSize", Number(f64::from(u.int(size))))?;
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn on_mode(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);
        u.put(
            u.get(this, "_modesOff")?,
            mode,
            Flag(!u.equals(u.at(u.get(this, "_modesOff")?, mode)?, Flag(true))),
        )?;
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn on_only_mode(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);

        let modes = u.send(this, "poolModes", &[])?;
        let mut m = Number(0.0);
        while u.compare(m, u.get(modes, "length")?, Comparison::Less) {
            u.iteration()?;
            u.put(
                u.get(this, "_modesOff")?,
                u.string(u.at(modes, m)?),
                Flag(!u.equals(u.string(u.at(modes, m)?), mode)),
            )?;
            m = Number(f64::from(u.int(Number((u.number(m)) + 1.0))));
        }
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn on_all_modes(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let modes = u.send(this, "poolModes", &[])?;
        let mut m = Number(0.0);
        while u.compare(m, u.get(modes, "length")?, Comparison::Less) {
            u.iteration()?;
            u.put(
                u.get(this, "_modesOff")?,
                u.string(u.at(modes, m)?),
                Flag(!u.equals(u.path(e, &["currentTarget", "data"])?, Flag(true))),
            )?;
            m = Number(f64::from(u.int(Number((u.number(m)) + 1.0))));
        }
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn render_foot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let buttons = u.list(&[
            u.list(&[
                u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_back")])?,
                u.get(this, "onBack")?,
                Null,
            ]),
            u.list(&[
                u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_create")])?,
                u.get(this, "onCreate")?,
                Flag(false),
            ]),
        ]);
        if !u.equals(
            u.get(this, "_botSize")?,
            u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
        ) {
            u.send(
                buttons,
                "push",
                &[u.list(&[
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_play_now")],
                    )?,
                    u.get(this, "onCreate")?,
                    Flag(true),
                ])],
            )?;
        }
        let made = u.send(u.get(this, "look")?, "footer", &[buttons])?;
        u.set(this, "_makeButtons", u.send(made, "slice", &[Number(1.0)])?)?;
        let last = u.at(made, Number((u.number(u.get(made, "length")?)) - (1.0)))?;
        u.set(
            this,
            "_missing",
            u.send(
                u.get(this, "look")?,
                "text",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.text(""),
                    u.add(&[u.get(last, "x")?, u.get(last, "width")?, Number(18.0)]),
                    Number(0.0),
                    Number(
                        ((((u.number(u.path(this, &["look", "_w"])?))
                            - (u.number(u.get(last, "x")?)))
                            - (u.number(u.get(last, "width")?)))
                            - (18.0))
                            - (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?)),
                    ),
                    Number(15.0),
                    if u.truth(u.send(u.get(this, "win")?, "poolIn", &[])?) {
                        Number(16747130.0)
                    } else {
                        Number(9675695.0)
                    },
                ],
            )?,
        )?;
        u.send(this, "showMissing", &[])?;
        Ok(Undefined)
    }

    fn show_missing(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut b: Value;

        let key = u.coerce(u.send(this, "missing", &[])?, Kind::String);
        {
            let iteration_values = u.get(this, "_makeButtons")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                b = u.at(iteration_values, key_of)?;
                u.set(b, "enabled", Flag(key.missing()))?;
            }
        }
        if u.get(this, "_missing")?.missing() {
            return Ok(Undefined);
        }
        let refused = u.coerce(
            if (u.equals(u.path(this, &["win", "_code"])?, Number(8.0)))
                && (!u.equals(
                    u.send(this, "roomVersion", &[])?,
                    u.get(u.class("survarium.rooms.RoomsCreate")?, "ANY_VERSION")?,
                ))
            {
                u.send(
                    u.get(this, "win")?,
                    "say",
                    &[u.text("st_srp_rooms_version_no_map")],
                )?
            } else {
                u.send(u.get(this, "win")?, "refusal", &[])?
            },
            Kind::String,
        );
        u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "fitLines",
            &[
                u.get(this, "_missing")?,
                if key.missing() {
                    refused
                } else {
                    u.send(u.get(this, "win")?, "say", &[key])?
                },
                Number(13.0),
                u.plus(
                    Number((u.number(u.path(this, &["look", "_h"])?)) - (46.0)),
                    Number(24.0),
                ),
            ],
        )?;
        Ok(Undefined)
    }

    fn missing(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.send(u.get(this, "win")?, "poolIn", &[])?)) {
            return Ok(u.text("st_srp_pvb_checking"));
        }
        let modes = u.send(this, "poolModes", &[])?;
        let mut any = Flag(false);
        let mut m = Number(0.0);
        while u.compare(m, u.get(modes, "length")?, Comparison::Less) {
            u.iteration()?;
            if u.truth(u.send(this, "modeOn", &[u.at(modes, m)?])?) {
                any = Flag(true);
            }
            m = Number(f64::from(u.int(Number((u.number(m)) + 1.0))));
        }
        if !(u.truth(any)) {
            return Ok(u.text("st_srp_rooms_need_mode"));
        }
        if !(u.truth(u.send(this, "poolChosen", &[])?)) {
            return Ok(u.text("st_srp_rooms_need_map"));
        }
        Ok(u.coerce(
            if u.truth(u.send(this, "pinFits", &[u.get(this, "_makePinText")?])?) {
                Null
            } else {
                if u.equals(u.get(this, "_makePinText")?, u.text("")) {
                    u.text("st_srp_rooms_need_pin")
                } else {
                    u.text("st_srp_rooms_pin_4_digits")
                }
            },
            Kind::String,
        ))
    }

    fn on_pin_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_makePin")?.missing() {
            return Ok(Undefined);
        }
        u.set(this, "_makePinText", u.path(this, &["_makePin", "text"])?)?;
        u.send(this, "showMissing", &[])?;
        Ok(Undefined)
    }

    fn render_maps(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut tile: Value;

        let x0 = Number(u.number(u.plus(
            u.get(u.class("survarium.rooms.RoomsCreate")?, "FORM_W")?,
            Number(24.0),
        )));
        let w = Number(
            ((u.number(u.path(this, &["look", "_w"])?)) - (u.number(x0)))
                - (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "MARGIN")?)),
        );
        let frame = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(frame, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(2503228.0)],
        )?;
        u.send(
            u.get(frame, "graphics")?,
            "beginFill",
            &[Number(527376.0), Number(0.78)],
        )?;
        u.send(
            u.get(frame, "graphics")?,
            "drawRect",
            &[
                x0,
                Number(46.0),
                w,
                Number(((u.number(u.path(this, &["look", "_h"])?)) - (46.0)) - (52.0)),
            ],
        )?;
        u.send(u.get(frame, "graphics")?, "endFill", &[])?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[frame])?;
        let tiles = u.send(this, "poolTiles", &[])?;
        let mut on = Number(0.0);
        let mut usable = Number(0.0);
        {
            let iteration_values = tiles;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tile = u.at(iteration_values, key_of)?;
                if u.truth(u.get(tile, "usable")?) {
                    usable = Number(f64::from(u.int(Number((u.number(usable)) + 1.0))));
                    if u.truth(u.get(tile, "on")?) {
                        on = Number(f64::from(u.int(Number((u.number(on)) + 1.0))));
                    }
                }
            }
        }
        let count = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                u.path(this, &["look", "_content"])?,
                u.add(&[
                    u.send(
                        u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_maps")])?,
                        "toUpperCase",
                        &[],
                    )?,
                    u.text(": "),
                    on,
                    u.text(" / "),
                    usable,
                ]),
                u.plus(x0, Number(16.0)),
                u.get(u.class("survarium.rooms.RoomsCreate")?, "MAPS_TOP")?,
                Number(220.0),
                Number(16.0),
                Number(15265522.0),
            ],
        )?;
        if u.compare(
            on,
            u.get(u.class("survarium.rooms.RoomsCreate")?, "VOTE_CARDS")?,
            Comparison::Greater,
        ) {
            u.send(
                u.get(this, "look")?,
                "textBeside",
                &[
                    count,
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_pool_hint")],
                    )?,
                    u.add(&[x0, Number(16.0), u.get(count, "textWidth")?, Number(24.0)]),
                    Number(((u.number(w)) - (u.number(u.get(count, "textWidth")?))) - (250.0)),
                    Number(14.0),
                    Number(9675695.0),
                ],
            )?;
        }
        u.send(
            this,
            "allAndNone",
            &[
                Number((u.number(u.plus(x0, w))) - (16.0)),
                u.get(u.class("survarium.rooms.RoomsCreate")?, "MAPS_TOP")?,
                u.text("maps"),
                u.get(this, "onAllMaps")?,
            ],
        )?;
        let area_x = Number(u.number(u.plus(x0, Number(16.0))));
        let area_w = Number((u.number(w)) - (40.0));
        let pics_x = Number(
            (((u.number(area_w)) - (2.0))
                - ((u.number(u.path(
                    u.class("survarium.rooms.RoomsCreate")?,
                    &["COLUMNS", "length"],
                )?)) * (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_W")?))))
                - (((u.number(u.path(
                    u.class("survarium.rooms.RoomsCreate")?,
                    &["COLUMNS", "length"],
                )?)) - (1.0))
                    * (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_GAP")?))),
        );
        let mut c = Number(0.0);
        while u.compare(
            c,
            u.path(
                u.class("survarium.rooms.RoomsCreate")?,
                &["COLUMNS", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                this,
                "weatherHead",
                &[
                    u.at(
                        u.get(u.class("survarium.rooms.RoomsCreate")?, "COLUMNS")?,
                        c,
                    )?,
                    u.add(&[
                        area_x,
                        pics_x,
                        Number(
                            (u.number(c))
                                * (u.number(u.plus(
                                    u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_W")?,
                                    u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_GAP")?,
                                ))),
                        ),
                    ]),
                    Number(95.0),
                    tiles,
                ],
            )?;
            c = Number(f64::from(u.int(Number((u.number(c)) + 1.0))));
        }
        u.send(
            u.get(this, "look")?,
            "line",
            &[
                u.path(this, &["look", "_content"])?,
                area_x,
                Number(122.0),
                area_w,
            ],
        )?;
        let top = Number(124.0);
        let room = Number(f64::from(u.int(Number(
            (((u.number(u.path(this, &["look", "_h"])?)) - (46.0)) - (8.0)) - (u.number(top)),
        ))));
        let row_h = Number(f64::from(u.int(Number(f64::from(u.int(Number(
            (u.number(room))
                / (f64::from(u.int(Number(
                    (u.number(room))
                        / (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "ROW_LEAST")?)),
                )))),
        )))))));
        let area = u.send(
            u.get(this, "look")?,
            "scrollBox",
            &[
                area_x,
                top,
                area_w,
                Number(
                    (f64::from(u.int(Number((u.number(room)) / (u.number(row_h))))))
                        * (u.number(row_h)),
                ),
                row_h,
            ],
        )?;
        let rows = u.send(this, "mapRows", &[tiles])?;
        let mut r = Number(0.0);
        while u.compare(r, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                area,
                "addChild",
                &[u.send(
                    this,
                    "mapRow",
                    &[
                        u.at(rows, r)?,
                        Number((u.number(r)) * (u.number(row_h))),
                        row_h,
                        area_w,
                        pics_x,
                    ],
                )?],
            )?;
            r = Number(f64::from(u.int(Number((u.number(r)) + 1.0))));
        }
        u.send(
            u.get(this, "look")?,
            "scrollDone",
            &[Number(
                (u.number(u.get(rows, "length")?)) * (u.number(row_h)),
            )],
        )?;
        Ok(Undefined)
    }

    fn weather_head(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weather = Number(f64::from(u.int(Value::arg(args, 0))));
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let tiles = Value::arg(args, 3);

        let all = Flag(u.truth(u.send(this, "weatherAllOn", &[weather, tiles])?));
        let head = u.construct(u.class("Sprite")?, &[])?;
        u.set(head, "x", x)?;
        u.set(head, "y", y)?;
        u.send(
            u.get(head, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.get(head, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_W")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "WEATHER_H")?,
            ],
        )?;
        u.send(u.get(head, "graphics")?, "endFill", &[])?;
        u.send(
            head,
            "addChild",
            &[u.send(
                u.get(this, "look")?,
                "box",
                &[
                    all,
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "WEATHER_H")?))
                            / (2.0),
                    ),
                ],
            )?],
        )?;
        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                head,
                u.send(
                    u.send(u.get(this, "win")?, "weatherName", &[weather])?,
                    "toUpperCase",
                    &[],
                )?,
                Number(26.0),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "WEATHER_H")?))
                        / (2.0),
                ),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_W")?)) - (26.0),
                ),
                Number(12.0),
                Number(15265522.0),
                u.text("left"),
                Number(10.0),
            ],
        )?;
        u.send(
            this,
            "pressed",
            &[
                head,
                u.plus(u.text("weather:"), weather),
                u.get(this, "onWeather")?,
            ],
        )?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[head])?;
        Ok(Undefined)
    }

    fn weather_all_on(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let weather = Number(f64::from(u.int(Value::arg(args, 0))));
        let tiles = Value::arg(args, 1);

        let mut tile: Value;
        let mut any = Flag(false);
        {
            let iteration_values = tiles;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tile = u.at(iteration_values, key_of)?;
                if (u.truth(u.get(tile, "usable")?))
                    && (u.equals(
                        u.send(
                            u.class("survarium.rooms.RoomsCreate")?,
                            "columnOf",
                            &[u.get(tile, "weather")?],
                        )?,
                        weather,
                    ))
                {
                    if !(u.truth(u.get(tile, "on")?)) {
                        return Ok(Flag(false));
                    }
                    any = Flag(true);
                }
            }
        }
        Ok(Flag(u.truth(any)))
    }

    fn column_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weather = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(
            if u.equals(weather, u.get(this, "BEFORE_RAIN")?) {
                u.get(this, "RAIN")?
            } else {
                weather
            },
        ))))
    }

    fn map_rows(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let tiles = Value::arg(args, 0);

        let mut tile: Value;
        let mut row: Value;
        let rows = u.list(&[]);
        let at = u.record(&[]);
        {
            let iteration_values = tiles;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tile = u.at(iteration_values, key_of)?;
                row = u.at(at, u.string(u.get(tile, "level")?))?;
                if row.missing() {
                    row = u.record(&[
                        ("level", u.get(tile, "level")?),
                        ("tiles", u.list(&[])),
                        ("usable", Flag(false)),
                        ("on", Flag(false)),
                    ]);
                    u.put(at, u.string(u.get(tile, "level")?), row)?;
                    u.send(rows, "push", &[row])?;
                }
                u.send(u.get(row, "tiles")?, "push", &[tile])?;
                if u.truth(u.get(tile, "usable")?) {
                    u.set(row, "usable", Flag(true))?;
                    if u.truth(u.get(tile, "on")?) {
                        u.set(row, "on", Flag(true))?;
                    }
                }
            }
        }
        Ok(rows)
    }

    fn map_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let map = Value::arg(args, 0);
        let y = Number(u.number(Value::arg(args, 1)));
        let row_h = Number(f64::from(u.int(Value::arg(args, 2))));
        let w = Number(u.number(Value::arg(args, 3)));
        let pics_x = Number(u.number(Value::arg(args, 4)));

        let mut tile: Value;
        let mut chip: Value;
        let middle = Number(f64::from(
            u.int(Number(((u.number(row_h)) - (1.0)) / (2.0))),
        ));
        let row = u.construct(u.class("Sprite")?, &[])?;
        u.set(row, "y", y)?;
        u.send(
            u.get(row, "graphics")?,
            "beginFill",
            &[Number(1976368.0), Number(1.0)],
        )?;
        u.send(
            u.get(row, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number((u.number(row_h)) - (1.0)),
                w,
                Number(1.0),
            ],
        )?;
        u.send(u.get(row, "graphics")?, "endFill", &[])?;
        let only_x = Number(
            ((u.number(pics_x))
                - (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_GAP")?)))
                - (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "ONLY_W")?)),
        );
        let name = u.construct(u.class("Sprite")?, &[])?;
        u.send(
            u.get(name, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.get(name, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                Number(
                    (u.number(only_x))
                        - (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_GAP")?)),
                ),
                Number((u.number(row_h)) - (1.0)),
            ],
        )?;
        u.send(u.get(name, "graphics")?, "endFill", &[])?;
        u.send(
            name,
            "addChild",
            &[u.send(u.get(this, "look")?, "box", &[u.get(map, "on")?, middle])?],
        )?;
        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                name,
                u.send(u.get(this, "win")?, "levelName", &[u.get(map, "level")?])?,
                Number(30.0),
                middle,
                Number(
                    ((u.number(only_x))
                        - (u.number(u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_GAP")?)))
                        - (30.0),
                ),
                Number(16.0),
                Number(15265522.0),
                u.text("left"),
                Number(12.0),
            ],
        )?;
        if u.truth(u.get(map, "usable")?) {
            u.send(
                this,
                "pressed",
                &[
                    name,
                    u.plus(u.text("map:"), u.get(map, "level")?),
                    u.get(this, "onMapRow")?,
                ],
            )?;
            u.send(
                row,
                "addChild",
                &[u.send(
                    this,
                    "onlyButton",
                    &[
                        only_x,
                        middle,
                        u.plus(u.text("onlyMap:"), u.get(map, "level")?),
                        u.get(this, "onOnlyMap")?,
                    ],
                )?],
            )?;
        } else {
            u.set(name, "alpha", Number(0.35))?;
        }
        u.send(row, "addChild", &[name])?;
        {
            let iteration_values = u.get(map, "tiles")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tile = u.at(iteration_values, key_of)?;
                chip = u.send(this, "picture", &[tile])?;
                u.set(
                    chip,
                    "x",
                    u.plus(
                        pics_x,
                        Number(
                            (u.number(u.send(
                                u.get(u.class("survarium.rooms.RoomsCreate")?, "COLUMNS")?,
                                "indexOf",
                                &[u.send(
                                    u.class("survarium.rooms.RoomsCreate")?,
                                    "columnOf",
                                    &[u.get(tile, "weather")?],
                                )?],
                            )?)) * (u.number(u.plus(
                                u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_W")?,
                                u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_GAP")?,
                            ))),
                        ),
                    ),
                )?;
                u.set(
                    chip,
                    "y",
                    Number(
                        (u.number(middle))
                            - ((u
                                .number(u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_H")?))
                                / (2.0)),
                    ),
                )?;
                u.send(row, "addChild", &[chip])?;
            }
        }
        Ok(row)
    }

    fn picture(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tile = Value::arg(args, 0);

        let chip = u.construct(u.class("Sprite")?, &[])?;
        let lit = Flag(u.truth({
            let test = u.get(tile, "on")?;
            if !u.truth(test) {
                test
            } else {
                u.get(tile, "usable")?
            }
        }));
        let pic = u.send(
            u.get(this, "look")?,
            "mapRender",
            &[
                u.get(tile, "level")?,
                u.get(tile, "weather")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_W")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_H")?,
                Number(2.0),
            ],
        )?;
        u.set(
            pic,
            "alpha",
            if u.truth(lit) {
                Number(1.0)
            } else {
                if u.truth(u.get(tile, "usable")?) {
                    Number(0.35)
                } else {
                    Number(0.1)
                }
            },
        )?;
        u.send(chip, "addChild", &[pic])?;
        let edge = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(edge, "graphics")?,
            "lineStyle",
            &[
                Number(1.0),
                if u.truth(lit) {
                    Number(14722638.0)
                } else {
                    Number(2503228.0)
                },
                if u.truth(u.get(tile, "usable")?) {
                    Number(1.0)
                } else {
                    Number(0.4)
                },
            ],
        )?;
        u.send(
            u.get(edge, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_W")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "PIC_H")?,
            ],
        )?;
        u.send(chip, "addChild", &[edge])?;
        if u.truth(u.get(tile, "usable")?) {
            u.send(
                this,
                "pressed",
                &[
                    chip,
                    u.plus(u.text("tile:"), u.get(tile, "key")?),
                    u.get(this, "onTile")?,
                ],
            )?;
        }
        Ok(chip)
    }

    fn on_map_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let level = u.coerce(Value::arg(args, 0), Kind::String);

        let mut one: Value;
        let mut tile: Value;
        let tiles = u.send(this, "poolTiles", &[])?;
        let mut any = Flag(false);
        {
            let iteration_values = tiles;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                one = u.at(iteration_values, key_of)?;
                if ((u.equals(u.string(u.get(one, "level")?), level))
                    && (u.truth(u.get(one, "on")?)))
                    && (u.truth(u.get(one, "usable")?))
                {
                    any = Flag(true);
                }
            }
        }
        {
            let iteration_values = tiles;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tile = u.at(iteration_values, key_of)?;
                if (u.equals(u.string(u.get(tile, "level")?), level))
                    && (u.truth(u.get(tile, "usable")?))
                {
                    u.put(u.get(this, "_off")?, u.get(tile, "key")?, any)?;
                }
            }
        }
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn on_only_map(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let level = u.coerce(Value::arg(args, 0), Kind::String);
        let mut tile: Value;
        {
            let iteration_values = u.send(this, "poolTiles", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tile = u.at(iteration_values, key_of)?;
                u.put(
                    u.get(this, "_off")?,
                    u.get(tile, "key")?,
                    Flag(!u.equals(u.string(u.get(tile, "level")?), level)),
                )?;
            }
        }
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn on_weather(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weather = u.coerce(Value::arg(args, 0), Kind::String);

        let mut tile: Value;
        let tiles = u.send(this, "poolTiles", &[])?;
        let out = Flag(u.truth(u.send(
            this,
            "weatherAllOn",
            &[Number(f64::from(u.int(weather))), tiles],
        )?));
        {
            let iteration_values = tiles;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tile = u.at(iteration_values, key_of)?;
                if u.equals(
                    u.send(
                        u.class("survarium.rooms.RoomsCreate")?,
                        "columnOf",
                        &[u.get(tile, "weather")?],
                    )?,
                    Number(f64::from(u.int(weather))),
                ) {
                    u.put(u.get(this, "_off")?, u.get(tile, "key")?, out)?;
                }
            }
        }
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn on_all_maps(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        let mut tile: Value;
        {
            let iteration_values = u.send(this, "poolTiles", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tile = u.at(iteration_values, key_of)?;
                u.put(
                    u.get(this, "_off")?,
                    u.get(tile, "key")?,
                    Flag(!u.equals(u.path(e, &["currentTarget", "data"])?, Flag(true))),
                )?;
            }
        }
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn on_tile(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        u.put(
            u.get(this, "_off")?,
            key,
            Flag(!u.equals(u.at(u.get(this, "_off")?, key)?, Flag(true))),
        )?;
        u.send(u.get(this, "win")?, "render", &[])?;
        Ok(Undefined)
    }

    fn mode_has_bots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_pool", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if (u.truth(u.get(u.at(u.path(this, &["win", "_pool"])?, i)?, "bots")?))
                && (u.equals(
                    Number(f64::from(u.int(
                        u.get(u.at(u.path(this, &["win", "_pool"])?, i)?, "mode")?,
                    ))),
                    mode,
                ))
            {
                return Ok(Flag(true));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn mode_usable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = Flag(u.equals(
                u.get(this, "_botSize")?,
                u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
            ));
            if u.truth(test) {
                test
            } else {
                u.send(this, "modeHasBots", &[mode])?
            }
        })))
    }

    fn mode_on(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = u.send(this, "modeUsable", &[mode])?;
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.at(u.get(this, "_modesOff")?, u.string(mode))?, Flag(true)))
            }
        })))
    }

    fn entry_usable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let p = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = Flag(!u.equals(
                u.at(u.get(this, "_modesOff")?, u.string(u.get(p, "mode")?))?,
                Flag(true),
            ));
            if !u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.equals(
                        u.get(this, "_botSize")?,
                        u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
                    ));
                    if u.truth(test) {
                        test
                    } else {
                        u.get(p, "bots")?
                    }
                }
            }
        })))
    }

    fn pool_modes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut row: Value;
        let mut i: Value;
        let modes = u.list(&[]);
        {
            let iteration_values = u.get(u.class("survarium.rooms.Modes")?, "MODES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                i = Number(0.0);
                while u.compare(
                    i,
                    u.path(this, &["win", "_pool", "length"])?,
                    Comparison::Less,
                ) {
                    u.iteration()?;
                    if u.equals(
                        Number(f64::from(u.int(
                            u.get(u.at(u.path(this, &["win", "_pool"])?, i)?, "mode")?,
                        ))),
                        u.get(row, "mode")?,
                    ) {
                        u.send(modes, "push", &[u.get(row, "mode")?])?;
                        break;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
        }
        Ok(modes)
    }

    fn pool_tiles(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut e: Value;
        let mut key: Value;
        let mut tile: Value;
        let tiles = u.list(&[]);
        let at = u.record(&[]);
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_pool", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            e = u.at(u.path(this, &["win", "_pool"])?, i)?;
            key = u.coerce(
                u.add(&[u.get(e, "level")?, u.text("_"), u.get(e, "weather")?]),
                Kind::String,
            );
            tile = u.at(at, key)?;
            if tile.missing() {
                tile = u.record(&[
                    ("key", key),
                    ("level", u.get(e, "level")?),
                    ("weather", u.get(e, "weather")?),
                    (
                        "on",
                        Flag(!u.equals(u.at(u.get(this, "_off")?, key)?, Flag(true))),
                    ),
                    ("usable", Flag(false)),
                ]);
                u.put(at, key, tile)?;
                u.send(tiles, "push", &[tile])?;
            }
            if u.truth(u.send(this, "entryUsable", &[e])?) {
                u.set(tile, "usable", Flag(true))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(tiles)
    }

    fn pool_came(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_waitsPool")?) {
            u.set(
                this,
                "_botSize",
                u.send(u.get(this, "win")?, "botSize", &[])?,
            )?;
        }
        u.set(this, "_waitsPool", Flag(false))?;
        u.send(this, "defaultPool", &[])?;
        Ok(Undefined)
    }

    fn default_pool(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_off", u.record(&[]))?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_pool", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.truth(u.get(u.at(u.path(this, &["win", "_pool"])?, i)?, "extra")?) {
                u.put(
                    u.get(this, "_off")?,
                    u.add(&[
                        u.get(u.at(u.path(this, &["win", "_pool"])?, i)?, "level")?,
                        u.text("_"),
                        u.get(u.at(u.path(this, &["win", "_pool"])?, i)?, "weather")?,
                    ]),
                    Flag(true),
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn pin_fits(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pin = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.truth({
            let test = u.send(u.pattern("^[0-9]{4}$", "")?, "test", &[pin])?;
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(!u.equals(
                        u.get(this, "_botSize")?,
                        u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
                    ));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(pin, u.text("")))
                    }
                }
            }
        })))
    }

    fn pool_chosen(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_pool", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.truth(u.send(
                this,
                "chosen",
                &[u.at(u.path(this, &["win", "_pool"])?, i)?],
            )?) {
                return Ok(Flag(true));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn chosen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let p = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(!u.equals(
                    u.at(
                        u.get(this, "_off")?,
                        u.add(&[u.get(p, "level")?, u.text("_"), u.get(p, "weather")?]),
                    )?,
                    Flag(true),
                ));
                if !u.truth(test) {
                    test
                } else {
                    u.send(this, "entryUsable", &[p])?
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(u.get(p, "index")?, Number(512.0), Comparison::Less))
            }
        })))
    }

    fn on_create(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mut p: Value;
        if (u.compare(
            u.path(this, &["win", "_steps", "length"])?,
            Number(0.0),
            Comparison::Greater,
        )) || (!u.equals(u.path(this, &["win", "_busyAt"])?, Number(0.0)))
        {
            return Ok(Undefined);
        }
        let typed_pin = u.coerce(
            if !u.get(this, "_makePin")?.missing() {
                u.path(this, &["_makePin", "text"])?
            } else {
                u.text("")
            },
            Kind::String,
        );
        if !(u.truth(u.send(this, "pinFits", &[typed_pin])?)) {
            u.send(u.get(this, "win")?, "pinRefused", &[])?;
            return Ok(Undefined);
        }
        u.set(u.get(this, "win")?, "_code", Number(0.0))?;
        let picked = u.list(&[]);
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_pool", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            p = u.at(u.path(this, &["win", "_pool"])?, i)?;
            if u.truth(u.send(this, "chosen", &[p])?) {
                u.send(picked, "push", &[u.get(p, "index")?])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if (!u.send(this, "missing", &[])?.missing())
            || (u.equals(u.get(picked, "length")?, Number(0.0)))
        {
            u.send(u.get(this, "win")?, "render", &[])?;
            return Ok(Undefined);
        }
        u.send(u.get(this, "win")?, "busy", &[e])?;
        u.set(this, "_making", u.send(this, "kept", &[typed_pin])?)?;
        u.set(
            this,
            "_playAtOnce",
            Flag(u.equals(u.path(e, &["currentTarget", "data"])?, Flag(true))),
        )?;
        u.set(
            u.get(this, "win")?,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(5000.0)),
        )?;
        u.send(
            u.class("survarium.rooms.RoomsWire")?,
            "sendCreate",
            &[u.send(
                u.class("survarium.rooms.RoomsWire")?,
                "createText",
                &[
                    typed_pin,
                    Flag(!u.equals(
                        u.get(this, "_botSize")?,
                        u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
                    )),
                    u.get(this, "_botSize")?,
                    u.send(this, "roomVersion", &[])?,
                    picked,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FORM_W", Number(420.0))?;
        u.set(this, "MARGIN", Number(14.0))?;
        u.set(
            this,
            "FORM_ROW_W",
            Number(
                (u.number(u.get(this, "FORM_W")?)) - ((2.0) * (u.number(u.get(this, "MARGIN")?))),
            ),
        )?;
        u.set(
            this,
            "BOXES_W",
            Number((u.number(u.get(this, "FORM_ROW_W")?)) - (2.0)),
        )?;
        u.set(this, "FORM_TOP", Number(61.0))?;
        u.set(this, "PART_GAP", Number(28.0))?;
        u.set(this, "UNDER_HEAD", Number(13.0))?;
        u.set(this, "UNDER_BUTTONS", Number(24.0))?;
        u.set(this, "CHOICE_H", Number(32.0))?;
        u.set(this, "MODE_H", Number(28.0))?;
        u.set(this, "MODE_PRESS_H", Number(26.0))?;
        u.set(this, "PIC_W", Number(104.0))?;
        u.set(this, "PIC_H", Number(46.0))?;
        u.set(this, "PIC_GAP", Number(8.0))?;
        u.set(this, "ONLY_W", Number(50.0))?;
        u.set(this, "ONLY_H", Number(22.0))?;
        u.set(this, "ROW_LEAST", Number(50.0))?;
        u.set(this, "MAPS_TOP", Number(70.0))?;
        u.set(this, "WEATHER_H", Number(24.0))?;
        u.set(
            this,
            "COLUMNS",
            u.list(&[Number(1.0), Number(3.0), Number(2.0)]),
        )?;
        u.set(this, "VERSION_X", Number(122.0))?;
        u.set(this, "VERSION_W", Number(220.0))?;
        u.set(this, "VERSION_H", Number(24.0))?;
        u.set(this, "VERSION_ROW_H", Number(30.0))?;
        u.set(this, "RAIN", Number(2.0))?;
        u.set(this, "BEFORE_RAIN", Number(5.0))?;
        u.set(this, "VOTE_CARDS", Number(4.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let win = Value::arg(args, 0);
        u.set(this, "_off", u.record(&[]))?;
        u.set(this, "_modesOff", u.record(&[]))?;
        u.set(this, "_makePinText", u.text(""))?;
        u.set(
            this,
            "_botSize",
            u.get(u.class("survarium.rooms.RoomsCreate")?, "NO_BOTS")?,
        )?;
        u.set(
            this,
            "_version",
            u.get(u.class("survarium.rooms.RoomsCreate")?, "ANY_VERSION")?,
        )?;
        u.set(this, "_makeButtons", u.list(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "win", win)?;
        u.set(this, "look", u.get(win, "look")?)?;
        Ok(Undefined)
    }
}

pub mod rooms_list {
    use super::*;
    pub const ROOMS_LIST: Panel = Panel {
        name: "survarium.rooms.RoomsList",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("SIDE_W", Kind::Number),
            Field("MEMBERS_W", Kind::Number),
            Field("ROW_H", Kind::Int),
            Field("PART_H", Kind::Int),
            Field("BESIDE_COUNT", Kind::Number),
            Field("TOP_ROW", Kind::Number),
            Field("HEADS_ROW", Kind::Number),
            Field("FIRST_LINE", Kind::Number),
            Field("SECOND_LINE", Kind::Number),
            Field("FACT_H", Kind::Int),
            Field("PARTS", Kind::Reference),
            Field("COLS", Kind::Reference),
            Method("columnX", column_x),
            Method("columnW", column_w),
        ],
        instance: &[
            Field("win", Kind::Reference),
            Field("look", Kind::Reference),
            Field("_selKey", Kind::Int),
            Field("_rowKey", Kind::Int),
            Field("_rowAt", Kind::Int),
            Field("_stateCells", Kind::Reference),
            Field("_shownRooms", Kind::Reference),
            Field("_rowTops", Kind::Reference),
            Field("_listHits", Kind::Reference),
            Field("_membersBox", Kind::Reference),
            Field("_membersH", Kind::Number),
            Field("_joinPin", Kind::Reference),
            Field("_pinText", Kind::String),
            Field("_pinFor", Kind::Int),
            Field("_pinForAt", Kind::Int),
            Method("render", render),
            Method("renderRow", render_row),
            Method("twoLines", two_lines),
            Method("line", line),
            Method("sizeText", size_text),
            Method("fillKey", fill_key),
            Method("renderSide", render_side),
            Method("memberRows", member_rows),
            Method("drawMembers", draw_members),
            Method("drawMember", draw_member),
            Method("listTimes", list_times),
            Method("onRow", on_row),
            Method("chosenRoom", chosen_room),
            Method("editingElsewhere", editing_elsewhere),
            Method("onKey", on_key),
            Method("onJoin", on_join),
            Method("queuedFor", queued_for),
            Method("joins", joins),
            Method("joinRoom", join_room),
            Method("joinWith", join_with),
            Method("joinFriend", join_friend),
            Method("pinAsked", pin_asked),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut queued: Value;
        let mut qi: Value;

        let mut part: Value;
        let mut headed: Value;
        let mut room: Value;
        let mut band: Value;

        let table_w = Number(
            ((u.number(u.path(this, &["look", "_w"])?))
                - (u.number(u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?)))
                - (42.0),
        );
        let count = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                u.path(this, &["look", "_content"])?,
                u.add(&[
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_servers")],
                    )?,
                    u.text(": "),
                    u.path(this, &["win", "_total"])?,
                ]),
                Number(14.0),
                u.get(u.class("survarium.rooms.RoomsList")?, "TOP_ROW")?,
                Number(200.0),
                Number(16.0),
                Number(15265522.0),
            ],
        )?;
        if !u.equals(u.send(u.get(this, "win")?, "refusal", &[])?, u.text("")) {
            u.send(
                u.class("survarium.rooms.RoomsLook")?,
                "fitLines",
                &[
                    u.send(
                        u.get(this, "look")?,
                        "text",
                        &[
                            u.path(this, &["look", "_content"])?,
                            u.text(""),
                            u.get(u.class("survarium.rooms.RoomsList")?, "BESIDE_COUNT")?,
                            Number(0.0),
                            Number(
                                ((u.number(u.plus(Number(14.0), table_w))) - (12.0))
                                    - (u.number(u.get(
                                        u.class("survarium.rooms.RoomsList")?,
                                        "BESIDE_COUNT",
                                    )?)),
                            ),
                            Number(15.0),
                            Number(16747130.0),
                        ],
                    )?,
                    u.send(u.get(this, "win")?, "refusal", &[])?,
                    Number(13.0),
                    u.get(u.class("survarium.rooms.RoomsList")?, "TOP_ROW")?,
                ],
            )?;
        } else if !u.equals(u.path(this, &["win", "_queueKey"])?, Number(0.0)) {
            queued = u.text("");
            qi = Number(0.0);
            while u.compare(
                qi,
                u.path(this, &["win", "_rooms", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.path(this, &["win", "_rooms"])?, qi)?, "key")?,
                    u.path(this, &["win", "_queueKey"])?,
                ) {
                    queued = u.coerce(
                        u.plus(
                            u.text(" · "),
                            u.get(u.at(u.path(this, &["win", "_rooms"])?, qi)?, "name")?,
                        ),
                        Kind::String,
                    );
                }
                qi = Number(f64::from(u.int(Number((u.number(qi)) + 1.0))));
            }
            u.send(
                u.get(this, "look")?,
                "textBeside",
                &[
                    count,
                    u.add(&[
                        u.send(
                            u.get(this, "win")?,
                            "say",
                            &[u.text("st_srp_rooms_in_queue")],
                        )?,
                        u.text(": "),
                        u.path(this, &["win", "_queuePlace"])?,
                        queued,
                    ]),
                    u.get(u.class("survarium.rooms.RoomsList")?, "BESIDE_COUNT")?,
                    Number(360.0),
                    Number(16.0),
                    Number(14722638.0),
                ],
            )?;
        }
        let heads = u.list(&[
            u.text("st_srp_rooms_name"),
            u.text("st_srp_rooms_map_mode"),
            u.text("st_srp_rooms_size"),
            u.text("st_srp_rooms_players"),
            u.text("st_srp_rooms_level"),
            u.text("st_srp_rooms_state"),
        ]);
        let name = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                u.path(this, &["look", "_content"])?,
                u.send(
                    u.send(u.get(this, "win")?, "say", &[u.at(heads, Number(0.0))?])?,
                    "toUpperCase",
                    &[],
                )?,
                Number(24.0),
                u.get(u.class("survarium.rooms.RoomsList")?, "HEADS_ROW")?,
                Number(
                    (u.number(u.send(
                        u.class("survarium.rooms.RoomsList")?,
                        "columnW",
                        &[Number(0.0), Number((u.number(table_w)) - (12.0))],
                    )?)) - (10.0),
                ),
                Number(12.0),
                Number(6254716.0),
                u.text("left"),
                Number(10.0),
            ],
        )?;
        let mut h = Number(f64::from(u.int(Number(1.0))));
        while u.compare(h, u.get(heads, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                u.get(this, "look")?,
                "textBeside",
                &[
                    name,
                    u.send(
                        u.send(u.get(this, "win")?, "say", &[u.at(heads, h)?])?,
                        "toUpperCase",
                        &[],
                    )?,
                    u.plus(
                        Number(14.0),
                        u.send(
                            u.class("survarium.rooms.RoomsList")?,
                            "columnX",
                            &[h, Number((u.number(table_w)) - (12.0))],
                        )?,
                    ),
                    u.send(
                        u.class("survarium.rooms.RoomsList")?,
                        "columnW",
                        &[h, Number((u.number(table_w)) - (12.0))],
                    )?,
                    Number(12.0),
                    Number(6254716.0),
                    u.text("left"),
                    Number(10.0),
                ],
            )?;
            h = Number(f64::from(u.int(Number((u.number(h)) + 1.0))));
        }
        u.send(
            u.get(this, "look")?,
            "line",
            &[
                u.path(this, &["look", "_content"])?,
                Number(14.0),
                Number(106.0),
                Number((u.number(table_w)) - (12.0)),
            ],
        )?;
        let inner = u.send(
            u.get(this, "look")?,
            "scrollBox",
            &[
                Number(14.0),
                Number(108.0),
                Number((u.number(table_w)) - (12.0)),
                Number((((u.number(u.path(this, &["look", "_h"])?)) - (46.0)) - (108.0)) - (8.0)),
            ],
        )?;
        let mut sel = Null;
        if u.equals(u.path(this, &["win", "_rooms", "length"])?, Number(0.0)) {
            u.send(
                u.get(this, "look")?,
                "text",
                &[
                    inner,
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[if u.truth(u.send(u.get(this, "win")?, "playLit", &[])?) {
                            u.text("st_srp_rooms_none")
                        } else {
                            if u.truth(u.send(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                "mayCreate",
                                &[],
                            )?) {
                                u.text("st_srp_rooms_none_no_play")
                            } else {
                                u.text("st_srp_rooms_none_quiet")
                            }
                        }],
                    )?,
                    Number(0.0),
                    Number(14.0),
                    Number((u.number(table_w)) - (20.0)),
                    Number(16.0),
                    Number(9675695.0),
                ],
            )?;
        }
        let mut y = Number(0.0);
        u.set(this, "_shownRooms", u.list(&[]))?;
        u.set(this, "_rowTops", u.record(&[]))?;
        {
            let iteration_values = u.get(u.class("survarium.rooms.RoomsList")?, "PARTS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                part = u.at(iteration_values, key_of)?;
                headed = Flag(false);
                {
                    let iteration_values = u.path(this, &["win", "_rooms"])?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        room = u.at(iteration_values, key_of)?;
                        if !(u.truth(u.send(part, "holds", &[u.get(room, "kind")?])?)) {
                            continue;
                        }
                        if !(u.truth(headed)) {
                            band = u.construct(u.class("Shape")?, &[])?;
                            u.send(
                                u.get(band, "graphics")?,
                                "beginFill",
                                &[Number(1844009.0), Number(1.0)],
                            )?;
                            u.send(
                                u.get(band, "graphics")?,
                                "drawRect",
                                &[
                                    Number(0.0),
                                    y,
                                    Number((u.number(table_w)) - (12.0)),
                                    Number(
                                        (u.number(u.get(
                                            u.class("survarium.rooms.RoomsList")?,
                                            "PART_H",
                                        )?)) - (1.0),
                                    ),
                                ],
                            )?;
                            u.send(u.get(band, "graphics")?, "endFill", &[])?;
                            u.send(inner, "addChild", &[band])?;
                            u.send(
                                u.get(this, "look")?,
                                "rowText",
                                &[
                                    inner,
                                    u.send(u.get(this, "win")?, "say", &[u.get(part, "name")?])?,
                                    Number(10.0),
                                    u.plus(
                                        y,
                                        Number(
                                            ((u.number(u.get(
                                                u.class("survarium.rooms.RoomsList")?,
                                                "PART_H",
                                            )?)) - (1.0))
                                                / (2.0),
                                        ),
                                    ),
                                    Number((u.number(table_w)) - (40.0)),
                                    Number(14.0),
                                    Number(15265522.0),
                                ],
                            )?;
                            y = Number(f64::from(u.int(u.plus(
                                y,
                                u.get(u.class("survarium.rooms.RoomsList")?, "PART_H")?,
                            ))));
                            headed = Flag(true);
                        }
                        if u.equals(u.get(this, "_selKey")?, Number(0.0)) {
                            u.set(this, "_selKey", u.get(room, "key")?)?;
                        }
                        if u.equals(u.get(room, "key")?, u.get(this, "_selKey")?) {
                            sel = room;
                        }
                        u.send(u.get(this, "_shownRooms")?, "push", &[room])?;
                        u.put(u.get(this, "_rowTops")?, u.string(u.get(room, "key")?), y)?;
                        u.send(
                            this,
                            "renderRow",
                            &[room, inner, y, Number((u.number(table_w)) - (12.0))],
                        )?;
                        y = Number(f64::from(u.int(
                            u.plus(y, u.get(u.class("survarium.rooms.RoomsList")?, "ROW_H")?),
                        )));
                    }
                }
            }
        }
        u.send(u.get(this, "look")?, "scrollDone", &[y])?;
        let mut joinable = Null;
        let mut j = Number(0.0);
        while u.compare(
            j,
            u.path(this, &["win", "_rooms", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(
                u.get(u.at(u.path(this, &["win", "_rooms"])?, j)?, "key")?,
                u.get(this, "_selKey")?,
            ) {
                joinable = u.at(u.path(this, &["win", "_rooms"])?, j)?;
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        let queued_here = Flag(u.truth(u.send(this, "queuedFor", &[joinable])?));
        let join_word = u.coerce(
            if u.truth(queued_here) {
                u.send(
                    u.get(this, "win")?,
                    "say",
                    &[u.text("st_srp_rooms_leave_queue")],
                )?
            } else {
                if ((!joinable.missing())
                    && ((u.truth(u.get(joinable, "rosterFull")?))
                        || (u.compare(
                            u.get(joinable, "players")?,
                            Number((u.number(u.get(joinable, "size")?)) * (2.0)),
                            Comparison::GreaterEqual,
                        ))))
                    && (u.path(this, &["win", "_room"])?.missing())
                {
                    u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_queue")])?
                } else {
                    u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_join")])?
                }
            },
            Kind::String,
        );
        let made = u.send(
            u.get(this, "look")?,
            "footer",
            &[if !joinable.missing() {
                u.list(&[
                    u.list(&[
                        u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_new")])?,
                        u.path(this, &["win", "createView", "onNew"])?,
                        Null,
                    ]),
                    u.list(&[join_word, u.get(this, "onJoin")?, joinable]),
                ])
            } else {
                u.list(&[u.list(&[
                    u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_new")])?,
                    u.path(this, &["win", "createView", "onNew"])?,
                    Null,
                ])])
            }],
        )?;
        if ((!joinable.missing()) && (!(u.truth(queued_here))))
            && ((!(u.truth(u.send(this, "joins", &[joinable])?)))
                || (!(u.truth(u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "mayEnter",
                    &[u.get(joinable, "max")?],
                )?))))
        {
            u.set(u.at(made, Number(1.0))?, "enabled", Flag(false))?;
            if u.truth(u.send(this, "joins", &[joinable])?) {
                u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "reasonTip",
                    &[
                        u.path(this, &["look", "_content"])?,
                        u.get(u.at(made, Number(1.0))?, "x")?,
                        u.get(u.at(made, Number(1.0))?, "y")?,
                        u.get(u.at(made, Number(1.0))?, "width")?,
                        u.get(u.at(made, Number(1.0))?, "height")?,
                    ],
                )?;
            }
        }
        if !(u.truth(u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "mayCreate",
            &[],
        )?)) {
            u.set(u.at(made, Number(0.0))?, "enabled", Flag(false))?;
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "reasonTip",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.get(u.at(made, Number(0.0))?, "x")?,
                    u.get(u.at(made, Number(0.0))?, "y")?,
                    u.get(u.at(made, Number(0.0))?, "width")?,
                    u.get(u.at(made, Number(0.0))?, "height")?,
                ],
            )?;
        }
        u.send(this, "renderSide", &[sel, u.plus(table_w, Number(28.0))])?;
        Ok(Undefined)
    }

    fn render_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        let inner = Value::arg(args, 1);
        let y = Number(f64::from(u.int(Value::arg(args, 2))));
        let tw = Number(u.number(Value::arg(args, 3)));

        let on = Flag(u.equals(u.get(room, "key")?, u.get(this, "_selKey")?));
        let row = u.construct(u.class("Sprite")?, &[])?;
        u.set(row, "y", y)?;
        u.send(
            u.get(row, "graphics")?,
            "beginFill",
            &[
                if u.truth(on) {
                    Number(3943440.0)
                } else {
                    Number(0.0)
                },
                if u.truth(on) {
                    Number(0.6)
                } else {
                    Number(0.01)
                },
            ],
        )?;
        u.send(
            u.get(row, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                tw,
                Number((u.number(u.get(u.class("survarium.rooms.RoomsList")?, "ROW_H")?)) - (1.0)),
            ],
        )?;
        u.send(u.get(row, "graphics")?, "endFill", &[])?;
        if u.truth(on) {
            u.send(
                u.get(row, "graphics")?,
                "beginFill",
                &[Number(14722638.0), Number(1.0)],
            )?;
            u.send(
                u.get(row, "graphics")?,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    Number(3.0),
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsList")?, "ROW_H")?)) - (1.0),
                    ),
                ],
            )?;
            u.send(u.get(row, "graphics")?, "endFill", &[])?;
        }
        u.send(
            u.get(row, "graphics")?,
            "beginFill",
            &[Number(1976368.0), Number(1.0)],
        )?;
        u.send(
            u.get(row, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number((u.number(u.get(u.class("survarium.rooms.RoomsList")?, "ROW_H")?)) - (1.0)),
                tw,
                Number(1.0),
            ],
        )?;
        u.send(u.get(row, "graphics")?, "endFill", &[])?;
        let mine = Flag(u.truth({
            let test = Flag(!u.path(this, &["win", "_room"])?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(room, "key")?, u.path(this, &["win", "_room", "key"])?))
            }
        }));
        let middle = Number(
            ((u.number(u.get(u.class("survarium.rooms.RoomsList")?, "ROW_H")?)) - (1.0)) / (2.0),
        );
        let name = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                row,
                u.text(""),
                Number(10.0),
                middle,
                Number(
                    (u.number(u.send(
                        u.class("survarium.rooms.RoomsList")?,
                        "columnW",
                        &[Number(0.0), tw],
                    )?)) - (10.0),
                ),
                Number(16.0),
                if u.truth(mine) {
                    Number(16765503.0)
                } else {
                    if u.truth(on) {
                        Number(16777215.0)
                    } else {
                        Number(15265522.0)
                    }
                },
            ],
        )?;
        u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "fitName",
            &[name, u.get(room, "name")?, u.text("")],
        )?;
        let e = u.send(u.get(this, "win")?, "entry", &[u.get(room, "map")?])?;
        if !e.missing() {
            u.send(
                this,
                "twoLines",
                &[
                    row,
                    Number(1.0),
                    tw,
                    u.add(&[
                        u.send(u.get(this, "win")?, "levelName", &[u.get(e, "level")?])?,
                        u.text(" · "),
                        u.send(u.get(this, "win")?, "weatherName", &[u.get(e, "weather")?])?,
                    ]),
                    Number(15265522.0),
                    u.send(u.get(this, "win")?, "modeName", &[u.get(e, "mode")?])?,
                    Number(9675695.0),
                ],
            )?;
        } else {
            u.send(
                u.get(this, "look")?,
                "textBeside",
                &[
                    name,
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_map_by_vote")],
                    )?,
                    u.send(
                        u.class("survarium.rooms.RoomsList")?,
                        "columnX",
                        &[Number(1.0), tw],
                    )?,
                    u.send(
                        u.class("survarium.rooms.RoomsList")?,
                        "columnW",
                        &[Number(1.0), tw],
                    )?,
                    Number(14.0),
                    Number(9675695.0),
                    u.text("left"),
                    Number(11.0),
                ],
            )?;
        }
        u.send(
            this,
            "twoLines",
            &[
                row,
                Number(2.0),
                tw,
                u.send(this, "sizeText", &[room])?,
                Number(15265522.0),
                u.send(
                    u.get(this, "win")?,
                    "say",
                    &[u.send(this, "fillKey", &[room])?],
                )?,
                Number(9675695.0),
            ],
        )?;
        u.send(
            this,
            "twoLines",
            &[
                row,
                Number(3.0),
                tw,
                u.send(
                    u.class("survarium.rooms.RoomsLook")?,
                    "fill",
                    &[room, u.get(room, "players")?],
                )?,
                Number(15265522.0),
                if u.truth(u.get(room, "waits")?) {
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_next_match")],
                    )?
                } else {
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[u.text("st_srp_rooms_open_slots"), u.get(room, "open")?],
                    )?
                },
                if u.truth(u.get(room, "waits")?) {
                    Number(14722638.0)
                } else {
                    if u.compare(u.get(room, "open")?, Number(0.0), Comparison::Greater) {
                        Number(9425295.0)
                    } else {
                        Number(6254716.0)
                    }
                },
            ],
        )?;
        u.send(
            u.get(this, "look")?,
            "textBeside",
            &[
                name,
                u.string(u.send(
                    u.class("survarium.Util")?,
                    "equipmentLevel",
                    &[u.get(room, "level")?],
                )?),
                u.send(
                    u.class("survarium.rooms.RoomsList")?,
                    "columnX",
                    &[Number(4.0), tw],
                )?,
                u.send(
                    u.class("survarium.rooms.RoomsList")?,
                    "columnW",
                    &[Number(4.0), tw],
                )?,
                Number(16.0),
                Number(15265522.0),
            ],
        )?;
        u.put(
            u.get(this, "_stateCells")?,
            u.string(u.get(room, "key")?),
            u.send(
                u.get(this, "look")?,
                "textBeside",
                &[
                    name,
                    u.send(u.get(this, "win")?, "phaseText", &[room])?,
                    u.send(
                        u.class("survarium.rooms.RoomsList")?,
                        "columnX",
                        &[Number(5.0), tw],
                    )?,
                    u.send(
                        u.class("survarium.rooms.RoomsList")?,
                        "columnW",
                        &[Number(5.0), tw],
                    )?,
                    Number(14.0),
                    if u.equals(u.get(room, "phase")?, Number(2.0)) {
                        Number(14722638.0)
                    } else {
                        if (u.equals(u.get(room, "phase")?, Number(3.0)))
                            || (u.equals(u.get(room, "phase")?, Number(1.0)))
                        {
                            Number(9425295.0)
                        } else {
                            Number(9675695.0)
                        }
                    },
                    u.text("left"),
                    Number(12.0),
                ],
            )?,
        )?;
        u.set(row, "name", u.string(u.get(room, "key")?))?;
        u.send(
            u.path(this, &["look", "presses"])?,
            "add",
            &[row, u.get(this, "onRow")?],
        )?;
        u.send(inner, "addChild", &[row])?;
        Ok(Undefined)
    }

    fn two_lines(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        let column = Number(f64::from(u.int(Value::arg(args, 1))));
        let tw = Number(u.number(Value::arg(args, 2)));
        let first = u.coerce(Value::arg(args, 3), Kind::String);
        let first_colour = Number(f64::from(u.int(Value::arg(args, 4)) as u32));
        let second = u.coerce(Value::arg(args, 5), Kind::String);
        let second_colour = Number(f64::from(u.int(Value::arg(args, 6)) as u32));

        let middle = Number(
            ((u.number(u.get(u.class("survarium.rooms.RoomsList")?, "ROW_H")?)) - (1.0)) / (2.0),
        );
        u.send(
            this,
            "line",
            &[
                row,
                column,
                tw,
                first,
                u.plus(
                    middle,
                    u.get(u.class("survarium.rooms.RoomsList")?, "FIRST_LINE")?,
                ),
                Number(14.0),
                first_colour,
            ],
        )?;
        u.send(
            this,
            "line",
            &[
                row,
                column,
                tw,
                second,
                u.plus(
                    middle,
                    u.get(u.class("survarium.rooms.RoomsList")?, "SECOND_LINE")?,
                ),
                Number(12.0),
                second_colour,
            ],
        )?;
        Ok(Undefined)
    }

    fn line(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        let column = Number(f64::from(u.int(Value::arg(args, 1))));
        let tw = Number(u.number(Value::arg(args, 2)));
        let value = u.coerce(Value::arg(args, 3), Kind::String);
        let middle = Number(u.number(Value::arg(args, 4)));
        let size = Number(f64::from(u.int(Value::arg(args, 5))));
        let colour = Number(f64::from(u.int(Value::arg(args, 6)) as u32));

        let field = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                row,
                value,
                u.send(
                    u.class("survarium.rooms.RoomsList")?,
                    "columnX",
                    &[column, tw],
                )?,
                middle,
                u.send(
                    u.class("survarium.rooms.RoomsList")?,
                    "columnW",
                    &[column, tw],
                )?,
                size,
                colour,
            ],
        )?;
        let foot =
            Number(u.number(u.send(u.class("survarium.rooms.Letters")?, "footOf", &[field])?));
        u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "fitSize",
            &[field, Number(11.0)],
        )?;
        u.send(
            u.class("survarium.rooms.Letters")?,
            "onFoot",
            &[field, foot],
        )?;
        Ok(Undefined)
    }

    fn size_text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        if u.compare(
            Number(f64::from(u.int(u.get(room, "ownPlayers")?))),
            Number(0.0),
            Comparison::Greater,
        ) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[u.text("st_srp_pvb_players"), u.get(room, "ownPlayers")?],
                )?,
                Kind::String,
            ));
        }
        if (u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "hasPin",
            &[u.get(room, "kind")?],
        )?)) && (!(u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "hasBots",
            &[u.get(room, "kind")?],
        )?))) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[u.text("st_srp_rooms_up_to"), Number(20.0)],
                )?,
                Kind::String,
            ));
        }
        Ok(u.coerce(
            u.send(
                u.class("survarium.rooms.RoomsText")?,
                "teamSize",
                &[u.get(room, "size")?],
            )?,
            Kind::String,
        ))
    }

    fn fill_key(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        Ok(u.coerce(
            if !(u.truth(u.send(
                u.class("survarium.constants.RoomKind")?,
                "isPrivate",
                &[u.get(room, "kind")?],
            )?)) {
                u.text("st_srp_rooms_size_fill")
            } else {
                if u.truth(u.send(
                    u.class("survarium.constants.RoomKind")?,
                    "hasBots",
                    &[u.get(room, "kind")?],
                )?) {
                    u.text("st_srp_rooms_size_bots")
                } else {
                    u.text("st_srp_rooms_size_people")
                }
            },
            Kind::String,
        ))
    }

    fn column_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let c = Number(f64::from(u.int(Value::arg(args, 0))));
        let w = Number(u.number(Value::arg(args, 1)));
        Ok(Number(
            (u.number(w)) * (u.number(u.at(u.get(this, "COLS")?, c)?)),
        ))
    }

    fn column_w(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let c = Number(f64::from(u.int(Value::arg(args, 0))));
        let w = Number(u.number(Value::arg(args, 1)));
        Ok(Number(
            ((u.number(w))
                * ((u.number(u.at(u.get(this, "COLS")?, u.plus(c, Number(1.0)))?))
                    - (u.number(u.at(u.get(this, "COLS")?, c)?))))
                - (6.0),
        ))
    }

    fn render_side(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));

        let crop: Value;
        let framed: Value;
        let pic: Value;
        let empty: Value;

        let mut fact: Value;
        let mut cell: Value;
        let pin_row: Value;
        let panel = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(panel, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(2503228.0)],
        )?;
        u.send(
            u.get(panel, "graphics")?,
            "beginFill",
            &[Number(527376.0), Number(0.78)],
        )?;
        u.send(
            u.get(panel, "graphics")?,
            "drawRect",
            &[
                x,
                Number(52.0),
                u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?,
                Number(((u.number(u.path(this, &["look", "_h"])?)) - (46.0)) - (60.0)),
            ],
        )?;
        u.send(u.get(panel, "graphics")?, "endFill", &[])?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[panel])?;
        u.set(this, "_membersBox", Null)?;
        if room.missing() {
            return Ok(Undefined);
        }
        let e = u.send(u.get(this, "win")?, "entry", &[u.get(room, "map")?])?;
        let facts = u.list(&[u.list(&[
            u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_level")])?,
            u.string(u.send(
                u.class("survarium.Util")?,
                "equipmentLevel",
                &[u.get(room, "level")?],
            )?),
        ])]);
        if !(u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "isPrivate",
            &[u.get(room, "kind")?],
        )?)) {
            u.send(
                facts,
                "push",
                &[u.list(&[
                    u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_max")])?,
                    u.send(u.get(this, "win")?, "levelText", &[u.get(room, "max")?])?,
                ])],
            )?;
        }
        u.send(
            facts,
            "push",
            &[
                u.list(&[
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_players")],
                    )?,
                    u.send(
                        u.class("survarium.rooms.RoomsLook")?,
                        "fill",
                        &[room, u.get(room, "players")?],
                    )?,
                ]),
                u.list(&[
                    u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_state")])?,
                    u.send(u.get(this, "win")?, "phaseText", &[room])?,
                ]),
            ],
        )?;
        let bottom = Number(((u.number(u.path(this, &["look", "_h"])?)) - (46.0)) - (14.0));
        let above = Number(u.number(u.add(&[
            Number(12.0),
            Number(30.0),
            Number(48.0),
            Number(
                (u.number(u.get(facts, "length")?))
                    * (u.number(u.get(u.class("survarium.rooms.RoomsList")?, "FACT_H")?)),
            ),
            if u.truth(u.send(
                u.class("survarium.constants.RoomKind")?,
                "hasPin",
                &[u.get(room, "kind")?],
            )?) {
                Number(36.0)
            } else {
                Number(0.0)
            },
            Number(10.0),
        ])));
        let need = Number(f64::from(u.int(Number(
            (u.number(u.send(this, "memberRows", &[room])?)) * (18.0),
        ))));
        let pic_h = Number(f64::from(u.int(Number(
            (150.0)
                - (f64::from(u.int(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(0.0),
                        u.send(
                            u.class("Math")?,
                            "min",
                            &[
                                Number(60.0),
                                Number(
                                    (u.number(need))
                                        - ((((u.number(bottom)) - (52.0)) - (150.0))
                                            - (u.number(above))),
                                ),
                            ],
                        )?,
                    ],
                )?))),
        ))));
        if !e.missing() {
            crop = u.construct(u.class("Shape")?, &[])?;
            u.send(
                u.get(crop, "graphics")?,
                "beginFill",
                &[Number(0.0), Number(1.0)],
            )?;
            u.send(
                u.get(crop, "graphics")?,
                "drawRect",
                &[
                    x,
                    Number(52.0),
                    u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?,
                    pic_h,
                ],
            )?;
            u.send(u.get(crop, "graphics")?, "endFill", &[])?;
            u.send(u.path(this, &["look", "_content"])?, "addChild", &[crop])?;
            framed = u.construct(u.class("Sprite")?, &[])?;
            pic = u.send(
                u.get(this, "look")?,
                "mapRender",
                &[
                    u.get(e, "level")?,
                    u.get(e, "weather")?,
                    u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?,
                    Number(150.0),
                ],
            )?;
            u.set(pic, "x", x)?;
            u.set(
                pic,
                "y",
                Number((52.0) - (f64::from(u.int(Number(((150.0) - (u.number(pic_h))) / (2.0)))))),
            )?;
            u.send(framed, "addChild", &[pic])?;
            u.send(u.path(this, &["look", "_content"])?, "addChild", &[framed])?;
            u.set(framed, "mask", crop)?;
        } else {
            empty = u.construct(u.class("Shape")?, &[])?;
            u.send(
                u.get(empty, "graphics")?,
                "lineStyle",
                &[Number(1.0), Number(2503228.0)],
            )?;
            u.send(
                u.get(empty, "graphics")?,
                "beginFill",
                &[Number(329739.0), Number(1.0)],
            )?;
            u.send(
                u.get(empty, "graphics")?,
                "drawRect",
                &[
                    x,
                    Number(52.0),
                    u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?,
                    pic_h,
                ],
            )?;
            u.send(u.get(empty, "graphics")?, "endFill", &[])?;
            u.send(u.path(this, &["look", "_content"])?, "addChild", &[empty])?;
        }
        let mut y = Number(u.number(u.add(&[Number(52.0), pic_h, Number(12.0)])));
        u.send(
            u.get(this, "look")?,
            "text",
            &[
                u.path(this, &["look", "_content"])?,
                u.get(room, "name")?,
                u.plus(x, Number(16.0)),
                y,
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?)) - (32.0),
                ),
                Number(20.0),
                Number(16777215.0),
            ],
        )?;
        y = Number(u.number(u.plus(y, Number(30.0))));
        if !e.missing() {
            u.send(
                u.get(this, "look")?,
                "text",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.add(&[
                        u.send(u.get(this, "win")?, "levelName", &[u.get(e, "level")?])?,
                        u.text(" · "),
                        u.send(u.get(this, "win")?, "weatherName", &[u.get(e, "weather")?])?,
                    ]),
                    u.plus(x, Number(16.0)),
                    y,
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?))
                            - (32.0),
                    ),
                    Number(15.0),
                    Number(9675695.0),
                ],
            )?;
            u.send(
                u.get(this, "look")?,
                "text",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.send(u.get(this, "win")?, "modeName", &[u.get(e, "mode")?])?,
                    u.plus(x, Number(16.0)),
                    u.plus(y, Number(20.0)),
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?))
                            - (32.0),
                    ),
                    Number(15.0),
                    Number(9675695.0),
                ],
            )?;
        } else {
            u.send(
                u.get(this, "look")?,
                "text",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_map_by_vote")],
                    )?,
                    u.plus(x, Number(16.0)),
                    y,
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?))
                            - (32.0),
                    ),
                    Number(15.0),
                    Number(9675695.0),
                ],
            )?;
        }
        y = Number(u.number(u.plus(y, Number(48.0))));
        let mut i = Number(0.0);
        while u.compare(i, u.get(facts, "length")?, Comparison::Less) {
            u.iteration()?;
            fact = u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.at(u.at(facts, i)?, Number(0.0))?,
                    u.plus(x, Number(16.0)),
                    u.plus(y, Number(12.0)),
                    Number(140.0),
                    Number(15.0),
                    Number(6254716.0),
                ],
            )?;
            cell = u.send(
                u.get(this, "look")?,
                "textBeside",
                &[
                    fact,
                    u.at(u.at(facts, i)?, Number(1.0))?,
                    u.plus(x, Number(160.0)),
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?))
                            - (176.0),
                    ),
                    Number(15.0),
                    Number(15265522.0),
                ],
            )?;
            if u.equals(i, Number((u.number(u.get(facts, "length")?)) - (1.0))) {
                u.put(u.get(this, "_stateCells")?, u.text("side"), cell)?;
            }
            y = Number(
                u.number(u.plus(y, u.get(u.class("survarium.rooms.RoomsList")?, "FACT_H")?)),
            );
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "hasPin",
            &[u.get(room, "kind")?],
        )?) {
            y = Number(u.number(u.plus(y, Number(6.0))));
            pin_row = Number(u.number(u.plus(y, Number((24.0) / (2.0)))));
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_pin")])?,
                    u.plus(x, Number(16.0)),
                    pin_row,
                    Number(60.0),
                    Number(15.0),
                    Number(6254716.0),
                ],
            )?;
            u.set(
                this,
                "_joinPin",
                u.send(
                    u.get(this, "look")?,
                    "input",
                    &[
                        u.path(this, &["look", "_content"])?,
                        u.plus(x, Number(160.0)),
                        pin_row,
                        u.get(this, "_pinText")?,
                    ],
                )?,
            )?;
            u.send(this, "pinAsked", &[room])?;
            y = Number(u.number(u.plus(y, u.plus(Number(24.0), Number(6.0)))));
        }
        u.send(
            u.get(this, "look")?,
            "line",
            &[
                u.path(this, &["look", "_content"])?,
                u.plus(x, Number(16.0)),
                u.plus(y, Number(2.0)),
                Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsList")?, "SIDE_W")?)) - (32.0),
                ),
            ],
        )?;
        y = Number(u.number(u.plus(y, Number(10.0))));
        u.set(this, "_membersBox", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(u.get(this, "_membersBox")?, "x", u.plus(x, Number(16.0)))?;
        u.set(u.get(this, "_membersBox")?, "y", y)?;
        u.send(
            u.path(this, &["look", "_content"])?,
            "addChild",
            &[u.get(this, "_membersBox")?],
        )?;
        u.set(
            this,
            "_membersH",
            Number((u.number(bottom)) - (u.number(y))),
        )?;
        u.send(this, "drawMembers", &[])?;
        Ok(Undefined)
    }

    fn member_rows(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);

        let n = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(20.0),
                u.send(
                    u.class("survarium.rooms.RoomsLook")?,
                    "occupied",
                    &[room, u.get(room, "players")?],
                )?,
            ],
        )?)));
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                Number(f64::from(
                    u.int(Number((u.number(u.plus(n, Number(1.0)))) / (2.0))),
                )),
            ],
        )?))))
    }

    fn draw_members(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut x: Value;
        let mut y: Value;
        let box_ = u.get(this, "_membersBox")?;
        u.set(this, "_listHits", u.list(&[]))?;
        if box_.missing() {
            return Ok(Undefined);
        }

        while u.compare(
            u.get(box_, "numChildren")?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(box_, "removeChildAt", &[Number(0.0)])?;
        }
        let room = u.send(this, "chosenRoom", &[])?;
        if (((!u.equals(u.path(this, &["win", "_view"])?, u.text("list"))) || (room.missing()))
            || (u.path(this, &["win", "_seen"])?.missing()))
            || (!u.equals(u.path(this, &["win", "_seen", "key"])?, u.get(room, "key")?))
        {
            return Ok(Undefined);
        }
        let all = u.path(this, &["win", "_seen", "members"])?;
        let occupied = Number(f64::from(u.int(u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "occupied",
            &[room, u.get(all, "length")?],
        )?)));
        let rows = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number((u.number(occupied)) / (2.0))],
                )?,
            ],
        )?)));
        let row_h = Number(f64::from(u.int(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(12.0),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(22.0),
                        Number((u.number(u.get(this, "_membersH")?)) / (u.number(rows))),
                    ],
                )?,
            ],
        )?))))));
        let size = Number(f64::from(u.int(
            if u.compare(row_h, Number(20.0), Comparison::GreaterEqual) {
                Number(14.0)
            } else {
                if u.compare(row_h, Number(17.0), Comparison::GreaterEqual) {
                    Number(13.0)
                } else {
                    Number(12.0)
                }
            },
        )));
        let col_w = Number(
            ((u.number(u.get(u.class("survarium.rooms.RoomsList")?, "MEMBERS_W")?)) - (12.0))
                / (2.0),
        );
        let mut i = Number(0.0);
        while u.compare(i, occupied, Comparison::Less) {
            u.iteration()?;
            x = Number(
                (f64::from(u.int(Number((u.number(i)) / (u.number(rows))))))
                    * (u.number(u.plus(col_w, Number(12.0)))),
            );
            y = Number(((u.number(i)) % (u.number(rows))) * (u.number(row_h)));
            if u.compare(
                u.plus(y, row_h),
                u.plus(u.get(this, "_membersH")?, Number(2.0)),
                Comparison::Greater,
            ) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if u.compare(i, u.get(all, "length")?, Comparison::Less) {
                u.send(
                    this,
                    "drawMember",
                    &[box_, u.at(all, i)?, x, y, col_w, row_h, size],
                )?;
            } else {
                u.send(
                    u.get(this, "look")?,
                    "botSlot",
                    &[
                        box_,
                        u.plus(x, Number(30.0)),
                        u.plus(y, Number((u.number(row_h)) / (2.0))),
                        Number((u.number(col_w)) - (30.0)),
                        size,
                        Flag(u.equals(u.get(room, "phase")?, Number(2.0))),
                    ],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn draw_member(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let m = Value::arg(args, 1);
        let x = Number(u.number(Value::arg(args, 2)));
        let y = Number(u.number(Value::arg(args, 3)));
        let w = Number(u.number(Value::arg(args, 4)));
        let row_h = Number(f64::from(u.int(Value::arg(args, 5))));
        let size = Number(f64::from(u.int(Value::arg(args, 6))));

        let row = u.construct(u.class("Sprite")?, &[])?;
        u.set(row, "x", x)?;
        u.set(row, "y", y)?;
        u.send(
            u.get(row, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.get(row, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, row_h],
        )?;
        u.send(u.get(row, "graphics")?, "endFill", &[])?;
        u.send(box_, "addChild", &[row])?;
        let middle = Number((u.number(row_h)) / (2.0));
        let mut name_x = Number(30.0);
        if !u.equals(u.get(m, "fit")?, Number(0.0)) {
            u.send(
                u.get(this, "look")?,
                "unfitMark",
                &[
                    row,
                    Number(37.0),
                    middle,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[Number(6.0), Number((u.number(middle)) - (1.0))],
                    )?,
                    Number((u.number(size)) - (2.0)),
                ],
            )?;
            name_x = Number(46.0);
        }
        let icon_w = Number(u.number(
            if u.compare(u.get(m, "squad")?, Number(0.0), Comparison::Greater) {
                u.plus(Number(16.0), Number(8.0))
            } else {
                Number(0.0)
            },
        ));
        let name_field = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                row,
                u.text(""),
                name_x,
                middle,
                Number(((u.number(w)) - (u.number(name_x))) - (u.number(icon_w))),
                size,
                u.send(u.class("survarium.rooms.RoomsLook")?, "memberColour", &[m])?,
            ],
        )?;
        u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "fitName",
            &[name_field, u.get(m, "name")?, u.text("")],
        )?;
        u.send(
            u.get(this, "look")?,
            "textBeside",
            &[
                name_field,
                u.string(u.send(
                    u.class("survarium.Util")?,
                    "equipmentLevel",
                    &[u.get(m, "gear")?],
                )?),
                Number(4.0),
                Number(22.0),
                Number((u.number(size)) - (1.0)),
                if u.equals(u.get(m, "fit")?, Number(2.0)) {
                    Number(14701375.0)
                } else {
                    Number(6254716.0)
                },
                u.text("right"),
            ],
        )?;
        u.send(
            u.get(this, "look")?,
            "squadIcon",
            &[
                row,
                name_field,
                u.get(m, "squad")?,
                Flag(u.equals(
                    u.get(m, "squad")?,
                    u.send(
                        u.class("survarium.rooms.RoomsLook")?,
                        "ourSquad",
                        &[u.path(this, &["win", "_seen", "members"])?],
                    )?,
                )),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[Number(14.0), Number((u.number(row_h)) - (4.0))],
                )?,
            ],
        )?;
        u.send(
            u.get(this, "_listHits")?,
            "push",
            &[u.record(&[
                ("control", row),
                ("name", u.get(m, "name")?),
                ("how", Number(4294967042.0)),
                ("player", u.get(m, "account")?),
            ])],
        )?;
        Ok(Undefined)
    }

    fn list_times(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut room: Value;
        let mut cell: Value;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_rooms", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            room = u.at(u.path(this, &["win", "_rooms"])?, i)?;
            cell = u.cast(
                u.at(u.get(this, "_stateCells")?, u.string(u.get(room, "key")?))?,
                u.class("TextField")?,
            );
            if !cell.missing() {
                u.set(
                    cell,
                    "text",
                    u.send(u.get(this, "win")?, "phaseText", &[room])?,
                )?;
            }
            if (u.equals(u.get(room, "key")?, u.get(this, "_selKey")?))
                && (!u.at(u.get(this, "_stateCells")?, u.text("side"))?.missing())
            {
                u.set(
                    u.cast(
                        u.at(u.get(this, "_stateCells")?, u.text("side"))?,
                        u.class("TextField")?,
                    ),
                    "text",
                    u.send(u.get(this, "win")?, "phaseText", &[room])?,
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn on_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);

        let key = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(row, "name")?)))),
        ));
        u.send(u.class("survarium.rooms.RoomsLook")?, "clickSound", &[])?;
        let now = Number(f64::from(u.int(u.builtin(Builtin::Time, &[])?)));
        if (u.equals(key, u.get(this, "_rowKey")?))
            && (u.compare(
                Number((u.number(now)) - (u.number(u.get(this, "_rowAt")?))),
                Number(450.0),
                Comparison::Less,
            ))
        {
            u.set(this, "_rowAt", Number(0.0))?;
            u.send(this, "joinRoom", &[u.send(this, "chosenRoom", &[])?])?;
            return Ok(Undefined);
        }
        u.set(this, "_rowKey", key)?;
        u.set(this, "_rowAt", now)?;
        u.set(this, "_selKey", key)?;
        u.send(u.get(this, "win")?, "render", &[])?;
        u.send(u.get(this, "win")?, "askMembers", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn chosen_room(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["win", "_rooms", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(
                u.get(u.at(u.path(this, &["win", "_rooms"])?, i)?, "key")?,
                u.get(this, "_selKey")?,
            ) {
                return u.at(u.path(this, &["win", "_rooms"])?, i);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Null)
    }

    fn editing_elsewhere(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let control = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = Flag(u.is(control, u.class("scaleform.clik.controls.TextInput")?));
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.is(control, u.class("TextField")?));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(control, u.get(this, "_joinPin")?))
                    }
                }
            }
        })))
    }

    fn on_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        let mut at = Number(0.0);
        let mut i = Number(0.0);
        let mut next = Number(0.0);
        let mut top = Number(f64::NAN);
        match (|| -> Reply<Option<Value>> {
            if (((!(u.truth(u.path(this, &["win", "_shown"])?)))
                || (!u.equals(u.path(this, &["win", "_view"])?, u.text("list"))))
                || (((!u.equals(u.get(e, "keyCode")?, u.get(u.class("Keyboard")?, "ENTER")?))
                    && (!u.equals(u.get(e, "keyCode")?, u.get(u.class("Keyboard")?, "UP")?)))
                    && (!u.equals(u.get(e, "keyCode")?, u.get(u.class("Keyboard")?, "DOWN")?))))
                || (u.truth(u.send(u.get(this, "win")?, "resultsUp", &[])?))
            {
                return Ok(Some(Undefined));
            }
            if (u.truth(u.send(this, "editingElsewhere", &[u.get(e, "target")?])?))
                || ((!u.path(this, &["win", "stage"])?.missing())
                    && (u.truth(u.send(
                        this,
                        "editingElsewhere",
                        &[u.path(this, &["win", "stage", "focus"])?],
                    )?)))
            {
                return Ok(Some(Undefined));
            }
            if u.equals(u.get(e, "keyCode")?, u.get(u.class("Keyboard")?, "ENTER")?) {
                u.send(this, "joinRoom", &[u.send(this, "chosenRoom", &[])?])?;
                return Ok(Some(Undefined));
            }
            at = Number(f64::from(u.int(Number(-1.0))));
            i = Number(0.0);
            while u.compare(
                i,
                u.path(this, &["_shownRooms", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.get(this, "_shownRooms")?, i)?, "key")?,
                    u.get(this, "_selKey")?,
                ) {
                    at = Number(f64::from(u.int(i)));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            next = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            Number((u.number(u.path(this, &["_shownRooms", "length"])?)) - (1.0)),
                            u.plus(
                                at,
                                if u.equals(
                                    u.get(e, "keyCode")?,
                                    u.get(u.class("Keyboard")?, "DOWN")?,
                                ) {
                                    Number(1.0)
                                } else {
                                    Number(-1.0)
                                },
                            ),
                        ],
                    )?,
                ],
            )?)));
            if (u.equals(u.path(this, &["_shownRooms", "length"])?, Number(0.0)))
                || (u.equals(next, at))
            {
                return Ok(Some(Undefined));
            }
            u.set(
                this,
                "_selKey",
                u.get(u.at(u.get(this, "_shownRooms")?, next)?, "key")?,
            )?;
            top = Number(u.number(if u.equals(next, Number(0.0)) {
                Number(0.0)
            } else {
                u.at(u.get(this, "_rowTops")?, u.string(u.get(this, "_selKey")?))?
            }));
            if u.compare(top, u.path(this, &["look", "_scrollPx"])?, Comparison::Less) {
                u.set(u.get(this, "look")?, "_scrollPx", top)?;
            } else if u.compare(
                u.plus(top, u.get(u.class("survarium.rooms.RoomsList")?, "ROW_H")?),
                u.plus(
                    u.path(this, &["look", "_scrollPx"])?,
                    u.path(this, &["look", "_scrollViewH"])?,
                ),
                Comparison::Greater,
            ) {
                u.set(
                    u.get(this, "look")?,
                    "_scrollPx",
                    Number(
                        (u.number(
                            u.plus(top, u.get(u.class("survarium.rooms.RoomsList")?, "ROW_H")?),
                        )) - (u.number(u.path(this, &["look", "_scrollViewH"])?)),
                    ),
                )?;
            }
            u.send(u.class("survarium.rooms.RoomsLook")?, "clickSound", &[])?;
            u.send(u.get(this, "win")?, "render", &[])?;
            u.send(u.get(this, "win")?, "askMembers", &[Flag(false)])?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn on_join(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let room = u.path(e, &["currentTarget", "data"])?;
        if (room.missing())
            || (u.compare(
                u.path(this, &["win", "_steps", "length"])?,
                Number(0.0),
                Comparison::Greater,
            ))
        {
            return Ok(Undefined);
        }
        u.send(u.get(this, "win")?, "busy", &[e])?;
        if u.truth(u.send(this, "queuedFor", &[room])?) {
            u.send(u.get(this, "win")?, "leaveQueue", &[])?;
        } else {
            u.send(this, "joinRoom", &[room])?;
        }
        Ok(Undefined)
    }

    fn queued_for(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(!room.missing());
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.path(this, &["win", "_room"])?.missing())
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.path(this, &["win", "_queueKey"])?, u.get(room, "key")?))
            }
        })))
    }

    fn joins(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = Flag(u.path(this, &["win", "_room"])?.missing());
            if u.truth(test) {
                test
            } else {
                {
                    let test = {
                        let test = Flag(
                            !u.equals(u.get(room, "key")?, u.path(this, &["win", "_room", "key"])?),
                        );
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(!(u.truth(u.get(room, "rosterFull")?)))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            u.get(room, "players")?,
                            Number((u.number(u.get(room, "size")?)) * (2.0)),
                            Comparison::Less,
                        ))
                    }
                }
            }
        })))
    }

    fn join_room(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        let preset = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(-1.0))),
        ));

        u.set(u.get(this, "win")?, "_openedByPlayAt", Number(0.0))?;
        if (((room.missing())
            || (u.compare(
                u.path(this, &["win", "_steps", "length"])?,
                Number(0.0),
                Comparison::Greater,
            )))
            || (!(u.truth(u.send(this, "joins", &[room])?))))
            || (!(u.truth(u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "mayEnter",
                &[u.get(room, "max")?],
            )?)))
        {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "win")?,
            "_busyAt",
            u.builtin(Builtin::Time, &[])?,
        )?;
        u.set(
            u.get(this, "win")?,
            "_stepsAt",
            u.path(this, &["win", "_busyAt"])?,
        )?;
        let start = Number(f64::from(u.int(
            if (u.truth(u.get(room, "rosterFull")?))
                || (u.compare(
                    u.get(room, "players")?,
                    Number((u.number(u.get(room, "size")?)) * (2.0)),
                    Comparison::GreaterEqual,
                ))
            {
                u.get(u.class("survarium.rooms.RoomsWire")?, "QUEUE")?
            } else {
                u.get(u.class("survarium.rooms.RoomsWire")?, "JOIN")?
            },
        )));
        u.set(u.get(this, "win")?, "_code", Number(0.0))?;
        u.set(u.get(this, "win")?, "_steps", u.list(&[]))?;
        let typed = u.coerce(
            if !u.get(this, "_joinPin")?.missing() {
                u.path(this, &["_joinPin", "text"])?
            } else {
                u.get(this, "_pinText")?
            },
            Kind::String,
        );
        if (u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "hasPin",
            &[u.get(room, "kind")?],
        )?)) && (!u.equals(u.get(typed, "length")?, Number(4.0)))
        {
            u.send(u.get(this, "win")?, "pinRefused", &[])?;
            return Ok(Undefined);
        }
        if u.compare(preset, Number(0.0), Comparison::Less) {
            u.send(u.get(this, "win")?, "askOffer", &[room])?;
            return Ok(Undefined);
        }
        let mut at = Number(f64::from(u.int(u.plus(start, u.get(room, "key")?))));
        if u.compare(preset, Number(0.0), Comparison::Greater) {
            at = Number(f64::from(u.int(u.add(&[
                u.get(u.class("survarium.rooms.RoomsWire")?, "PRESET")?,
                Number(((u.number(preset)) - (1.0)) * (100000.0)),
                u.get(room, "key")?,
            ]))));
        }
        if u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "hasPin",
            &[u.get(room, "kind")?],
        )?) {
            u.send(u.path(this, &["win", "_steps"])?, "push", &[at])?;
            u.send(
                u.get(this, "win")?,
                "ask",
                &[
                    u.plus(
                        u.get(u.class("survarium.rooms.RoomsWire")?, "PIN")?,
                        Number(f64::from(u.int(typed))),
                    ),
                    Number(1.0),
                ],
            )?;
        } else {
            u.send(u.get(this, "win")?, "ask", &[at, Number(1.0)])?;
        }
        u.set(
            u.get(this, "win")?,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(5000.0)),
        )?;
        Ok(Undefined)
    }

    fn join_with(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        let preset = Number(f64::from(u.int(Value::arg(args, 1))));
        u.send(this, "joinRoom", &[room, preset])?;
        Ok(Undefined)
    }

    fn join_friend(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        u.set(
            this,
            "_selKey",
            Number(f64::from(u.int(u.get(room, "key")?))),
        )?;
        u.set(u.get(this, "look")?, "_scrollPx", Number(0.0))?;
        if u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "hasPin",
            &[u.get(room, "kind")?],
        )?) {
            u.set(this, "_pinFor", u.get(this, "_selKey")?)?;
            u.set(this, "_pinForAt", u.builtin(Builtin::Time, &[])?)?;
            u.set(this, "_pinText", u.text(""))?;
            if !u.get(this, "_joinPin")?.missing() {
                u.set(u.get(this, "_joinPin")?, "text", u.text(""))?;
            }
            u.send(u.get(this, "win")?, "askList", &[])?;
            u.send(u.get(this, "win")?, "render", &[])?;
            return Ok(Undefined);
        }
        u.send(u.get(this, "win")?, "render", &[])?;
        u.send(this, "joinRoom", &[room])?;
        Ok(Undefined)
    }

    fn pin_asked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        if ((u.equals(u.get(this, "_pinFor")?, Number(0.0)))
            || (!u.equals(u.get(room, "key")?, u.get(this, "_pinFor")?)))
            || (u.get(this, "_joinPin")?.missing())
        {
            return Ok(Undefined);
        }
        if u.compare(
            Number(
                (u.number(u.builtin(Builtin::Time, &[])?)) - (u.number(u.get(this, "_pinForAt")?)),
            ),
            Number(3000.0),
            Comparison::Greater,
        ) {
            u.set(this, "_pinFor", Number(0.0))?;
            return Ok(Undefined);
        }
        u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "setFocus",
            &[u.get(this, "_joinPin")?],
        )?;
        Ok(Undefined)
    }

    fn init_shared_callback(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let kind = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(
            !(u.truth(u.send(
                u.class("survarium.constants.RoomKind")?,
                "isPrivate",
                &[kind],
            )?)),
        ))
    }

    fn init_shared_callback_2(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let kind = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = u.send(u.class("survarium.constants.RoomKind")?, "hasBots", &[kind])?;
            if !u.truth(test) {
                test
            } else {
                Flag(
                    !(u.truth(u.send(
                        u.class("survarium.constants.RoomKind")?,
                        "hasPin",
                        &[kind],
                    )?)),
                )
            }
        })))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        u.set(this, "SIDE_W", Number(330.0))?;
        u.set(
            this,
            "MEMBERS_W",
            Number((u.number(u.get(this, "SIDE_W")?)) - (32.0)),
        )?;
        u.set(this, "ROW_H", Number(42.0))?;
        u.set(this, "PART_H", Number(28.0))?;
        u.set(this, "BESIDE_COUNT", Number(220.0))?;
        u.set(this, "TOP_ROW", Number(64.0))?;
        u.set(this, "HEADS_ROW", Number(94.0))?;
        u.set(this, "FIRST_LINE", Number(-8.0))?;
        u.set(this, "SECOND_LINE", Number(9.0))?;
        u.set(this, "FACT_H", Number(26.0))?;
        u.set(
            this,
            "PARTS",
            u.list(&[
                u.record(&[
                    ("name", u.text("st_srp_rooms_part_open")),
                    ("holds", u.bind(scope, init_shared_callback)),
                ]),
                u.record(&[
                    ("name", u.text("st_srp_rooms_part_bots")),
                    ("holds", u.bind(scope, init_shared_callback_2)),
                ]),
                u.record(&[
                    ("name", u.text("st_srp_rooms_part_pin")),
                    (
                        "holds",
                        u.get(u.class("survarium.constants.RoomKind")?, "hasPin")?,
                    ),
                ]),
            ]),
        )?;
        u.set(
            this,
            "COLS",
            u.list(&[
                Number(0.0),
                Number(0.163),
                Number(0.475),
                Number(0.641),
                Number(0.774),
                Number(0.859),
                Number(1.0),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let win = Value::arg(args, 0);
        u.set(this, "_stateCells", u.record(&[]))?;
        u.set(this, "_shownRooms", u.list(&[]))?;
        u.set(this, "_rowTops", u.record(&[]))?;
        u.set(this, "_listHits", u.list(&[]))?;
        u.set(this, "_membersH", Number(150.0))?;
        u.set(this, "_pinText", u.text(""))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "win", win)?;
        u.set(this, "look", u.get(win, "look")?)?;
        Ok(Undefined)
    }
}

pub mod rooms_look {
    use super::*;
    pub const ROOMS_LOOK: Panel = Panel {
        name: "survarium.rooms.RoomsLook",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("GOLD", Kind::Uint),
            Field("RED", Kind::Uint),
            Field("REFUSED", Kind::Uint),
            Field("YELLOW", Kind::Uint),
            Field("YELLOW_HALF", Kind::Number),
            Field("YELLOW_GLOW", Kind::Number),
            Field("YELLOW_TINT", Kind::Reference),
            Field("RED_TINT", Kind::Reference),
            Field("LIGHT", Kind::Uint),
            Field("GREY", Kind::Uint),
            Field("DIM", Kind::Uint),
            Field("GREEN", Kind::Uint),
            Field("HEAD_H", Kind::Number),
            Field("FOOT_H", Kind::Number),
            Field("FOOT_MIDDLE", Kind::Number),
            Field("BUTTON_H", Kind::Number),
            Field("INPUT_W", Kind::Int),
            Field("INPUT_H", Kind::Int),
            Field("BOX_H", Kind::Int),
            Field("DOTS", Kind::String),
            Field("FIT_SPARE", Kind::Number),
            Field("_renders", Kind::Reference),
            Method("modeColour", mode_colour),
            Method("skinTint", skin_tint),
            Method("caretToEnd", caret_to_end),
            Method("card", card),
            Method("cover", cover),
            Method("fitSize", fit_size),
            Method("fitAlike", fit_alike),
            Method("fitLines", fit_lines),
            Method("fitName", fit_name),
            Method("places", places),
            Method("occupied", occupied),
            Method("fill", fill),
            Method("memberColour", member_colour),
            Field("SQUAD_ICON_W", Kind::Int),
            Field("OUR_SQUAD", Kind::Uint),
            Field("OTHER_SQUAD", Kind::Uint),
            Field("SQUAD_ICONS", Kind::Reference),
            Method("markSquads", mark_squads),
            Method("ourSquad", our_squad),
            Method("clickSound", click_sound),
            Method("gameSound", game_sound),
        ],
        instance: &[
            Field("_content", Kind::Reference),
            Field("_backdrop", Kind::Reference),
            Field("_font", Kind::String),
            Field("_bold", Kind::Reference),
            Field("_w", Kind::Number),
            Field("_h", Kind::Number),
            Field("presses", Kind::Reference),
            Field("_scrollInner", Kind::Reference),
            Field("_scrollThumb", Kind::Reference),
            Field("_scrollTop", Kind::Number),
            Field("_scrollViewH", Kind::Number),
            Field("_scrollTotal", Kind::Number),
            Field("_scrollBarX", Kind::Number),
            Field("_scrollPx", Kind::Number),
            Field("_scrollGrab", Kind::Number),
            Field("_scrollStep", Kind::Number),
            Method("text", text),
            Method("rowText", row_text),
            Method("textBeside", text_beside),
            Method("fitted", fitted),
            Method("button", button),
            Method("footer", footer),
            Method("closeButton", close_button),
            Method("headButton", head_button),
            Method("scrollBox", scroll_box),
            Method("scrollDone", scroll_done),
            Method("applyScroll", apply_scroll),
            Method("onThumb", on_thumb),
            Method("onThumbMove", on_thumb_move),
            Method("onThumbUp", on_thumb_up),
            Method("input", input),
            Method("focusAtEnd", focus_at_end),
            Method("onRelease", on_release),
            Method("onCaretFrame", on_caret_frame),
            Method("line", line),
            Method("box", box_),
            Method("mapRender", map_render),
            Method("renderClass", render_class),
            Method("botSlot", bot_slot),
            Method("unfitMark", unfit_mark),
            Method("squadIcon", squad_icon),
            Method("onWheel", on_wheel),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn mode_colour(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0))));

        let row = u.send(u.class("survarium.rooms.RoomsText")?, "modeRow", &[mode])?;
        Ok(Number(f64::from(u.int(
            if (!row.missing()) && (!u.equals(u.get(row, "colour")?, u.text(""))) {
                Number(f64::from(
                    u.int(u.builtin(Builtin::ParseInt, &[u.get(row, "colour")?, Number(16.0)])?)
                        as u32,
                ))
            } else {
                Number(5935029.0)
            },
        ) as u32)))
    }

    fn skin_tint(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let btn = Value::arg(args, 0);
        let tint = Value::arg(args, 1);

        let mut part: Value;
        let box_ = u.cast(btn, u.class("DisplayObjectContainer")?);
        if box_.missing() {
            return Ok(Undefined);
        }
        u.set(
            u.get(box_, "transform")?,
            "colorTransform",
            u.construct(u.class("ColorTransform")?, &[])?,
        )?;
        let mut field = Null;
        match (|| -> Reply<Option<Value>> {
            field = u.cast(u.get(btn, "textField")?, u.class("DisplayObject")?);
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        let mut i = Number(0.0);
        while u.compare(i, u.get(box_, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            part = u.send(box_, "getChildAt", &[i])?;
            if (!field.missing())
                && ((u.equals(part, field))
                    || ((u.is(part, u.class("DisplayObjectContainer")?))
                        && (u.truth(u.send(
                            u.cast(part, u.class("DisplayObjectContainer")?),
                            "contains",
                            &[field],
                        )?))))
            {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            u.set(u.get(part, "transform")?, "colorTransform", tint)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(u.number(Value::arg(args, 2)));
        let y = Number(u.number(Value::arg(args, 3)));
        let w = Number(u.number(Value::arg(args, 4)));
        let size = Number(u.number(Value::arg(args, 5)));
        let color = Number(f64::from(u.int(Value::arg(args, 6)) as u32));
        let align = u.coerce(args.get(7).copied().unwrap_or(u.text("left")), Kind::String);

        let tf = u.construct(u.class("TextField")?, &[])?;
        let format = u.construct(
            u.class("TextFormat")?,
            &[u.get(this, "_font")?, size, color, u.get(this, "_bold")?],
        )?;
        u.set(format, "align", align)?;
        u.set(tf, "defaultTextFormat", format)?;
        u.set(tf, "embedFonts", Flag(true))?;
        u.set(tf, "selectable", Flag(false))?;
        u.set(tf, "mouseEnabled", Flag(false))?;
        u.set(tf, "multiline", Flag(false))?;
        u.set(tf, "wordWrap", Flag(false))?;
        u.set(tf, "x", x)?;
        u.set(tf, "y", y)?;
        u.set(tf, "width", w)?;
        u.set(tf, "height", u.plus(size, Number(8.0)))?;
        u.set(tf, "text", value)?;
        u.send(box_, "addChild", &[tf])?;
        Ok(tf)
    }

    fn row_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(u.number(Value::arg(args, 2)));
        let middle = Number(u.number(Value::arg(args, 3)));
        let w = Number(u.number(Value::arg(args, 4)));
        let size = Number(u.number(Value::arg(args, 5)));
        let colour = Number(f64::from(u.int(Value::arg(args, 6)) as u32));
        let align = u.coerce(args.get(7).copied().unwrap_or(u.text("left")), Kind::String);
        let smallest = Number(f64::from(
            u.int(
                args.get(8)
                    .copied()
                    .unwrap_or(u.get(u.class("int")?, "MAX_VALUE")?),
            ),
        ));

        let tf = u.send(
            this,
            "fitted",
            &[box_, value, x, w, size, colour, align, smallest],
        )?;
        u.send(
            u.class("survarium.rooms.Letters")?,
            "onMiddle",
            &[tf, middle],
        )?;
        Ok(tf)
    }

    fn text_beside(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let main = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(u.number(Value::arg(args, 2)));
        let w = Number(u.number(Value::arg(args, 3)));
        let size = Number(u.number(Value::arg(args, 4)));
        let colour = Number(f64::from(u.int(Value::arg(args, 5)) as u32));
        let align = u.coerce(args.get(6).copied().unwrap_or(u.text("left")), Kind::String);
        let smallest = Number(f64::from(
            u.int(
                args.get(7)
                    .copied()
                    .unwrap_or(u.get(u.class("int")?, "MAX_VALUE")?),
            ),
        ));

        let tf = u.send(
            this,
            "fitted",
            &[
                u.cast(u.get(main, "parent")?, u.class("Sprite")?),
                value,
                x,
                w,
                size,
                colour,
                align,
                smallest,
            ],
        )?;
        u.send(
            u.class("survarium.rooms.Letters")?,
            "onFoot",
            &[
                tf,
                u.send(u.class("survarium.rooms.Letters")?, "footOf", &[main])?,
            ],
        )?;
        Ok(tf)
    }

    fn fitted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(u.number(Value::arg(args, 2)));
        let w = Number(u.number(Value::arg(args, 3)));
        let size = Number(u.number(Value::arg(args, 4)));
        let colour = Number(f64::from(u.int(Value::arg(args, 5)) as u32));
        let align = u.coerce(Value::arg(args, 6), Kind::String);
        let smallest = Number(f64::from(u.int(Value::arg(args, 7))));

        let tf = u.send(
            this,
            "text",
            &[box_, value, x, Number(0.0), w, size, colour, align],
        )?;
        if u.compare(smallest, size, Comparison::Less) {
            u.send(
                u.class("survarium.rooms.RoomsLook")?,
                "fitSize",
                &[tf, smallest],
            )?;
        }
        Ok(tf)
    }

    fn button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let label = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(u.number(Value::arg(args, 2)));
        let y = Number(u.number(Value::arg(args, 3)));
        let w = Number(u.number(Value::arg(args, 4)));
        let handler = Value::arg(args, 5);
        let data = args.get(6).copied().unwrap_or(Null);
        let h = Number(
            u.number(
                args.get(7)
                    .copied()
                    .unwrap_or(u.get(u.class("survarium.rooms.RoomsLook")?, "BUTTON_H")?),
            ),
        );
        let primary = Flag(u.truth(args.get(8).copied().unwrap_or(Flag(false))));

        let mut red = Null;
        let cls: Value;
        let mut b = Null;
        if u.truth(primary) {
            match (|| -> Reply<Option<Value>> {
                red = u.cast(
                    u.builtin(Builtin::Definition, &[u.text("SrvButtonSkinnedRed")])?,
                    u.class("Class")?,
                );
                b = u.construct(red, &[])?;
                if u.get(b, "textField")?.missing() {
                    b = Null;
                }
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {
                    b = Null;
                }
            }
        }
        if b.missing() {
            cls = u.cast(
                u.builtin(Builtin::Definition, &[u.text("SrvButtonSkinned")])?,
                u.class("Class")?,
            );
            b = u.construct(cls, &[])?;
        }
        u.set(b, "label", label)?;
        u.set(b, "x", x)?;
        u.set(b, "y", y)?;
        u.send(box_, "addChild", &[b])?;
        match (|| -> Reply<Option<Value>> {
            u.send(b, "setSize", &[w, h])?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {
                u.set(b, "width", w)?;
                u.set(b, "height", h)?;
            }
        }

        u.set(b, "data", data)?;
        u.send(
            b,
            "addEventListener",
            &[
                u.text("buttonClick"),
                handler,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(u.get(this, "presses")?, "addButton", &[b])?;
        Ok(b)
    }

    fn footer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let buttons = Value::arg(args, 0);
        let at = Number(u.number(args.get(1).copied().unwrap_or(Number(-1.0))));

        let mut b: Value;
        let made = u.list(&[]);
        let y = Number(
            (u.number(u.get(this, "_h")?))
                - (u.number(u.get(u.class("survarium.rooms.RoomsLook")?, "FOOT_H")?)),
        );
        let strip = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(strip, "graphics")?,
            "beginFill",
            &[Number(461066.0), Number(1.0)],
        )?;
        u.send(
            u.get(strip, "graphics")?,
            "drawRect",
            &[
                Number(1.0),
                y,
                Number((u.number(u.get(this, "_w")?)) - (2.0)),
                Number(1.0),
            ],
        )?;
        u.send(u.get(strip, "graphics")?, "endFill", &[])?;
        u.send(
            u.get(strip, "graphics")?,
            "beginFill",
            &[Number(2764596.0), Number(1.0)],
        )?;
        u.send(
            u.get(strip, "graphics")?,
            "drawRect",
            &[
                Number(1.0),
                u.plus(y, Number(1.0)),
                Number((u.number(u.get(this, "_w")?)) - (2.0)),
                Number(1.0),
            ],
        )?;
        u.send(u.get(strip, "graphics")?, "endFill", &[])?;
        u.send(
            u.get(strip, "graphics")?,
            "beginFill",
            &[Number(1382427.0), Number(1.0)],
        )?;
        u.send(
            u.get(strip, "graphics")?,
            "drawRect",
            &[
                Number(1.0),
                u.plus(y, Number(2.0)),
                Number((u.number(u.get(this, "_w")?)) - (2.0)),
                Number((u.number(u.get(u.class("survarium.rooms.RoomsLook")?, "FOOT_H")?)) - (3.0)),
            ],
        )?;
        u.send(u.get(strip, "graphics")?, "endFill", &[])?;
        u.send(u.get(this, "_content")?, "addChild", &[strip])?;
        let bw = Number(170.0);
        let gap = Number(12.0);
        let x = Number(
            u.number(if u.compare(at, Number(0.0), Comparison::GreaterEqual) {
                at
            } else {
                Number(
                    (((u.number(u.get(this, "_w")?))
                        - ((u.number(u.get(buttons, "length")?)) * (u.number(bw))))
                        - (((u.number(u.get(buttons, "length")?)) - (1.0)) * (u.number(gap))))
                        / (2.0),
                )
            }),
        );
        let mut i = Number(0.0);
        while u.compare(i, u.get(buttons, "length")?, Comparison::Less) {
            u.iteration()?;
            b = u.send(
                this,
                "button",
                &[
                    u.get(this, "_content")?,
                    u.at(u.at(buttons, i)?, Number(0.0))?,
                    u.plus(x, Number((u.number(i)) * (u.number(u.plus(bw, gap))))),
                    y,
                    bw,
                    u.at(u.at(buttons, i)?, Number(1.0))?,
                    u.at(u.at(buttons, i)?, Number(2.0))?,
                ],
            )?;
            u.send(b, "validateNow", &[])?;
            u.set(
                b,
                "y",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (u.number(u.plus(
                            y,
                            u.get(u.class("survarium.rooms.RoomsLook")?, "FOOT_MIDDLE")?,
                        ))) - ((u.number(u.get(b, "height")?)) / (2.0)),
                    )],
                )?,
            )?;
            u.send(made, "push", &[b])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(made)
    }

    fn close_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let handler = Value::arg(args, 0);
        let mut cls = Null;
        let mut b = Undefined;
        match (|| -> Reply<Option<Value>> {
            cls = u.cast(
                u.builtin(Builtin::Definition, &[u.text("SquareVloseBtnChIL")])?,
                u.class("Class")?,
            );
            b = u.construct(cls, &[])?;
            u.set(b, "x", Number((u.number(u.get(this, "_w")?)) - (38.0)))?;
            u.set(b, "y", Number(2.0))?;
            u.send(u.get(this, "_content")?, "addChild", &[b])?;
            u.send(
                b,
                "addEventListener",
                &[
                    u.text("buttonClick"),
                    handler,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(u.get(this, "presses")?, "addButton", &[b])?;
            Ok(Some(Undefined))
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.send(
            this,
            "headButton",
            &[
                u.text("×"),
                Number(
                    ((u.number(u.get(this, "_w")?))
                        - ((u.number(u.get(u.class("survarium.rooms.RoomsLook")?, "HEAD_H")?))
                            - (2.0)))
                        - (2.0),
                ),
                handler,
            ],
        )?;
        Ok(Undefined)
    }

    fn head_button_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.set(u.get(outer, "over")?, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn head_button_callback_2(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.set(u.get(outer, "over")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn head_button_callback_3(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(outer, "handler", &[Null])?;
        Ok(Undefined)
    }

    fn head_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("handler", Value::arg(args, 2)),
            ("over", Null),
        ]);
        let glyph = u.coerce(Value::arg(args, 0), Kind::String);
        let x = Number(u.number(Value::arg(args, 1)));

        let size =
            Number((u.number(u.get(u.class("survarium.rooms.RoomsLook")?, "HEAD_H")?)) - (4.0));
        let b = u.construct(u.class("Sprite")?, &[])?;
        u.set(b, "x", x)?;
        u.set(b, "y", Number(3.0))?;
        let face = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(face, "graphics")?,
            "beginFill",
            &[Number(4871003.0), Number(1.0)],
        )?;
        u.send(
            u.get(face, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), size, size],
        )?;
        u.send(u.get(face, "graphics")?, "endFill", &[])?;
        u.send(
            u.get(face, "graphics")?,
            "beginFill",
            &[Number(856082.0), Number(1.0)],
        )?;
        u.send(
            u.get(face, "graphics")?,
            "drawRect",
            &[
                Number(1.0),
                Number(1.0),
                Number((u.number(size)) - (2.0)),
                Number((u.number(size)) - (2.0)),
            ],
        )?;
        u.send(u.get(face, "graphics")?, "endFill", &[])?;
        u.send(b, "addChild", &[face])?;
        u.set(scope, "over", u.construct(u.class("Shape")?, &[])?)?;
        u.send(
            u.path(scope, &["over", "graphics"])?,
            "beginFill",
            &[Number(16777215.0), Number(0.12)],
        )?;
        u.send(
            u.path(scope, &["over", "graphics"])?,
            "drawRect",
            &[
                Number(1.0),
                Number(1.0),
                Number((u.number(size)) - (2.0)),
                Number((u.number(size)) - (2.0)),
            ],
        )?;
        u.send(u.path(scope, &["over", "graphics"])?, "endFill", &[])?;
        u.set(u.get(scope, "over")?, "visible", Flag(false))?;
        u.send(b, "addChild", &[u.get(scope, "over")?])?;
        u.send(
            this,
            "text",
            &[
                b,
                glyph,
                Number(0.0),
                if u.equals(glyph, u.text("×")) {
                    Number(0.0)
                } else {
                    Number(-1.0)
                },
                size,
                Number(17.0),
                Number(15133163.0),
                u.text("center"),
            ],
        )?;
        u.send(
            b,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.bind(scope, head_button_callback),
            ],
        )?;
        u.send(
            b,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.bind(scope, head_button_callback_2),
            ],
        )?;
        u.send(
            u.get(this, "presses")?,
            "add",
            &[b, u.bind(scope, head_button_callback_3)],
        )?;
        u.send(u.get(this, "_content")?, "addChild", &[b])?;
        Ok(Undefined)
    }

    fn scroll_box(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let y = Number(u.number(Value::arg(args, 1)));
        let w = Number(u.number(Value::arg(args, 2)));
        let h = Number(u.number(Value::arg(args, 3)));
        let step = Number(u.number(args.get(4).copied().unwrap_or(Number(60.0))));

        u.set(this, "_scrollStep", step)?;
        let holder = u.construct(u.class("Sprite")?, &[])?;
        u.set(holder, "x", x)?;
        u.set(holder, "y", y)?;
        let mask = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(mask, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(1.0)],
        )?;
        u.send(
            u.get(mask, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.send(u.get(mask, "graphics")?, "endFill", &[])?;
        u.send(holder, "addChild", &[mask])?;
        let inner = u.construct(u.class("Sprite")?, &[])?;
        u.send(holder, "addChild", &[inner])?;
        u.set(inner, "mask", mask)?;
        u.send(u.get(this, "_content")?, "addChild", &[holder])?;
        u.set(this, "_scrollInner", inner)?;
        u.send(
            u.get(this, "presses")?,
            "showRowsIn",
            &[inner, u.construct(u.class("Rectangle")?, &[x, y, w, h])?],
        )?;
        u.set(this, "_scrollTop", y)?;
        u.set(this, "_scrollViewH", h)?;
        u.set(this, "_scrollBarX", u.add(&[x, w, Number(4.0)]))?;
        Ok(inner)
    }

    fn scroll_done(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let total = Number(u.number(Value::arg(args, 0)));
        let track: Value;
        let th: Value;
        u.set(this, "_scrollTotal", total)?;
        if u.compare(total, u.get(this, "_scrollViewH")?, Comparison::Greater) {
            track = u.construct(u.class("Shape")?, &[])?;
            u.send(
                u.get(track, "graphics")?,
                "beginFill",
                &[Number(988443.0), Number(1.0)],
            )?;
            u.send(
                u.get(track, "graphics")?,
                "drawRect",
                &[
                    u.get(this, "_scrollBarX")?,
                    u.get(this, "_scrollTop")?,
                    Number(6.0),
                    u.get(this, "_scrollViewH")?,
                ],
            )?;
            u.send(u.get(track, "graphics")?, "endFill", &[])?;
            u.send(u.get(this, "_content")?, "addChild", &[track])?;
            u.set(this, "_scrollThumb", u.construct(u.class("Sprite")?, &[])?)?;
            u.set(u.get(this, "_scrollThumb")?, "name", u.text("scroll:thumb"))?;
            th = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(30.0),
                    Number(
                        ((u.number(u.get(this, "_scrollViewH")?))
                            * (u.number(u.get(this, "_scrollViewH")?)))
                            / (u.number(total)),
                    ),
                ],
            )?));
            u.send(
                u.path(this, &["_scrollThumb", "graphics"])?,
                "beginFill",
                &[Number(5005424.0), Number(1.0)],
            )?;
            u.send(
                u.path(this, &["_scrollThumb", "graphics"])?,
                "drawRect",
                &[Number(0.0), Number(0.0), Number(6.0), th],
            )?;
            u.send(u.path(this, &["_scrollThumb", "graphics"])?, "endFill", &[])?;
            u.set(
                u.get(this, "_scrollThumb")?,
                "x",
                u.get(this, "_scrollBarX")?,
            )?;
            u.send(
                u.get(this, "presses")?,
                "add",
                &[u.get(this, "_scrollThumb")?, u.get(this, "onThumb")?],
            )?;
            u.send(
                u.get(this, "_content")?,
                "addChild",
                &[u.get(this, "_scrollThumb")?],
            )?;
        } else {
            u.set(this, "_scrollThumb", Null)?;
        }
        u.send(this, "applyScroll", &[])?;
        Ok(Undefined)
    }

    fn apply_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let room: Value;
        if u.get(this, "_scrollInner")?.missing() {
            return Ok(Undefined);
        }
        let most = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                Number(
                    (u.number(u.get(this, "_scrollTotal")?))
                        - (u.number(u.get(this, "_scrollViewH")?)),
                ),
            ],
        )?));
        u.set(
            this,
            "_scrollPx",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(u.class("Math")?, "min", &[most, u.get(this, "_scrollPx")?])?,
                ],
            )?,
        )?;
        u.set(
            u.get(this, "_scrollInner")?,
            "y",
            Number(-(u.number(u.get(this, "_scrollPx")?))),
        )?;
        if !u.get(this, "_scrollThumb")?.missing() {
            room = Number(
                (u.number(u.get(this, "_scrollViewH")?))
                    - (u.number(u.path(this, &["_scrollThumb", "height"])?)),
            );
            u.set(
                u.get(this, "_scrollThumb")?,
                "y",
                u.plus(
                    u.get(this, "_scrollTop")?,
                    if u.compare(most, Number(0.0), Comparison::Greater) {
                        Number(
                            ((u.number(room)) * (u.number(u.get(this, "_scrollPx")?)))
                                / (u.number(most)),
                        )
                    } else {
                        Number(0.0)
                    },
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn on_thumb(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let thumb = Value::arg(args, 0);
        u.set(
            this,
            "_scrollGrab",
            Number(
                (u.number(u.path(this, &["_content", "mouseY"])?)) - (u.number(u.get(thumb, "y")?)),
            ),
        )?;
        u.send(
            u.path(this, &["_content", "stage"])?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "onThumbMove")?,
            ],
        )?;
        u.send(
            u.path(this, &["_content", "stage"])?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "onThumbUp")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_thumb_move(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_scrollThumb")?.missing() {
            return Ok(Undefined);
        }
        let room = Number(
            (u.number(u.get(this, "_scrollViewH")?))
                - (u.number(u.path(this, &["_scrollThumb", "height"])?)),
        );
        let most = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                Number(
                    (u.number(u.get(this, "_scrollTotal")?))
                        - (u.number(u.get(this, "_scrollViewH")?)),
                ),
            ],
        )?));
        let at = Number(
            ((u.number(u.path(this, &["_content", "mouseY"])?))
                - (u.number(u.get(this, "_scrollGrab")?)))
                - (u.number(u.get(this, "_scrollTop")?)),
        );
        u.set(
            this,
            "_scrollPx",
            if u.compare(room, Number(0.0), Comparison::Greater) {
                Number(((u.number(most)) * (u.number(at))) / (u.number(room)))
            } else {
                Number(0.0)
            },
        )?;
        u.send(this, "applyScroll", &[])?;
        Ok(Undefined)
    }

    fn on_thumb_up(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.send(
            u.get(e, "currentTarget")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "onThumbMove")?,
            ],
        )?;
        u.send(
            u.get(e, "currentTarget")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "onThumbUp")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let middle = Number(u.number(Value::arg(args, 2)));
        let value = u.coerce(Value::arg(args, 3), Kind::String);

        let tf = u.send(
            this,
            "text",
            &[
                box_,
                value,
                x,
                Number(
                    (u.number(middle))
                        - ((u.number(u.get(u.class("survarium.rooms.RoomsLook")?, "INPUT_H")?))
                            / (2.0)),
                ),
                u.get(u.class("survarium.rooms.RoomsLook")?, "INPUT_W")?,
                Number(16.0),
                u.get(u.class("survarium.rooms.RoomsLook")?, "GOLD")?,
            ],
        )?;
        u.set(
            tf,
            "height",
            u.get(u.class("survarium.rooms.RoomsLook")?, "INPUT_H")?,
        )?;
        u.set(tf, "background", Flag(true))?;
        u.set(tf, "backgroundColor", Number(461325.0))?;
        u.set(tf, "border", Flag(true))?;
        u.set(tf, "borderColor", Number(3819604.0))?;
        u.set(tf, "type", u.get(u.class("TextFieldType")?, "INPUT")?)?;
        u.set(tf, "restrict", u.text("0-9"))?;
        u.set(tf, "maxChars", Number(4.0))?;
        u.set(tf, "selectable", Flag(true))?;
        u.set(tf, "mouseEnabled", Flag(true))?;
        u.set(tf, "tabEnabled", Flag(true))?;
        u.send(
            tf,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "onRelease")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "presses")?,
            "add",
            &[tf, u.get(this, "focusAtEnd")?],
        )?;
        Ok(tf)
    }

    fn focus_at_end(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tf = Value::arg(args, 0);
        u.send(u.class("scaleform.gfx.FocusManager")?, "setFocus", &[tf])?;
        u.send(u.class("survarium.rooms.RoomsLook")?, "caretToEnd", &[tf])?;
        u.send(
            tf,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onCaretFrame")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_release(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "caretToEnd",
            &[u.cast(u.get(e, "currentTarget")?, u.class("TextField")?)],
        )?;
        Ok(Undefined)
    }

    fn on_caret_frame(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let tf = u.cast(u.get(e, "currentTarget")?, u.class("TextField")?);
        u.send(
            tf,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onCaretFrame")?,
            ],
        )?;
        u.send(u.class("survarium.rooms.RoomsLook")?, "caretToEnd", &[tf])?;
        Ok(Undefined)
    }

    fn caret_to_end(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let tf = Value::arg(args, 0);
        u.send(
            tf,
            "setSelection",
            &[
                u.path(tf, &["text", "length"])?,
                u.path(tf, &["text", "length"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn line(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let y = Number(u.number(Value::arg(args, 2)));
        let w = Number(u.number(Value::arg(args, 3)));

        let s = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(s, "graphics")?,
            "beginFill",
            &[Number(2503228.0), Number(1.0)],
        )?;
        u.send(u.get(s, "graphics")?, "drawRect", &[x, y, w, Number(1.0)])?;
        u.send(u.get(s, "graphics")?, "endFill", &[])?;
        u.send(box_, "addChild", &[s])?;
        Ok(Undefined)
    }

    fn box_(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let on = Flag(u.truth(Value::arg(args, 0)));
        let middle = Number(u.number(Value::arg(args, 1)));
        let mut cls = Null;
        let mut b = Null;

        match (|| -> Reply<Option<Value>> {
            cls = u.cast(
                u.builtin(
                    Builtin::Definition,
                    &[if u.truth(on) {
                        u.text("check_checked")
                    } else {
                        u.text("check_unchecked")
                    }],
                )?,
                u.class("Class")?,
            );
            b = u.construct(
                u.class("Bitmap")?,
                &[u.cast(u.construct(cls, &[])?, u.class("BitmapData")?)],
            )?;
            u.set(
                b,
                "y",
                Number(
                    (u.number(middle))
                        - ((u.number(u.get(u.class("survarium.rooms.RoomsLook")?, "BOX_H")?))
                            / (2.0)),
                ),
            )?;
            Ok(Some(b))
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        let drawn = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(drawn, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(7178137.0)],
        )?;
        u.send(
            u.get(drawn, "graphics")?,
            "beginFill",
            &[
                if u.truth(on) {
                    u.get(u.class("survarium.rooms.RoomsLook")?, "GOLD")?
                } else {
                    Number(988443.0)
                },
                Number(1.0),
            ],
        )?;
        u.send(
            u.get(drawn, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number((u.number(middle)) - (8.0)),
                Number(16.0),
                Number(16.0),
            ],
        )?;
        u.send(u.get(drawn, "graphics")?, "endFill", &[])?;
        Ok(drawn)
    }

    fn map_render(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let level = Number(f64::from(u.int(Value::arg(args, 0))));
        let weather = Number(f64::from(u.int(Value::arg(args, 1))));
        let w = Number(f64::from(u.int(Value::arg(args, 2))));
        let h = Number(f64::from(u.int(Value::arg(args, 3))));
        let pixels_per_unit = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(1.0))),
        ));
        let top = Number(u.number(args.get(5).copied().unwrap_or(Number(0.5))));

        let mut cls = Null;
        let pw = Number(f64::from(
            u.int(Number((u.number(w)) * (u.number(pixels_per_unit)))),
        ));
        let ph = Number(f64::from(
            u.int(Number((u.number(h)) * (u.number(pixels_per_unit)))),
        ));
        let key = u.coerce(
            u.add(&[
                level,
                u.text("_"),
                weather,
                u.text("_"),
                pw,
                u.text("x"),
                ph,
                u.text("_"),
                top,
            ]),
            Kind::String,
        );
        let mut small = u.cast(
            u.at(
                u.get(u.class("survarium.rooms.RoomsLook")?, "_renders")?,
                key,
            )?,
            u.class("BitmapData")?,
        );
        if small.missing() {
            match (|| -> Reply<Option<Value>> {
                cls = u.send(this, "renderClass", &[level, weather])?;
                small = u.send(
                    u.class("survarium.rooms.RoomsLook")?,
                    "cover",
                    &[
                        u.cast(u.construct(cls, &[])?, u.class("BitmapData")?),
                        pw,
                        ph,
                        top,
                    ],
                )?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {
                    small = u.construct(
                        u.class("BitmapData")?,
                        &[pw, ph, Flag(false), Number(329739.0)],
                    )?;
                }
            }

            u.put(
                u.get(u.class("survarium.rooms.RoomsLook")?, "_renders")?,
                key,
                small,
            )?;
        }
        u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "card",
            &[small, w, h],
        )
    }

    fn card(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let picture = Value::arg(args, 0);
        let w = Number(f64::from(u.int(Value::arg(args, 1))));
        let h = Number(f64::from(u.int(Value::arg(args, 2))));

        let shown = u.construct(
            u.class("Bitmap")?,
            &[
                picture,
                u.get(u.class("PixelSnapping")?, "NEVER")?,
                Flag(true),
            ],
        )?;
        u.set(shown, "width", w)?;
        u.set(shown, "height", h)?;
        Ok(shown)
    }

    fn cover(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let big = Value::arg(args, 0);
        let w = Number(f64::from(u.int(Value::arg(args, 1))));
        let h = Number(f64::from(u.int(Value::arg(args, 2))));
        let top = Number(u.number(args.get(3).copied().unwrap_or(Number(0.5))));

        let small = u.construct(
            u.class("BitmapData")?,
            &[w, h, Flag(false), Number(329739.0)],
        )?;
        let scale = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number((u.number(w)) / (u.number(u.get(big, "width")?))),
                Number((u.number(h)) / (u.number(u.get(big, "height")?))),
            ],
        )?));
        let m = u.construct(u.class("Matrix")?, &[])?;
        u.send(m, "scale", &[scale, scale])?;
        u.send(
            m,
            "translate",
            &[
                Number(
                    ((u.number(w)) - ((u.number(u.get(big, "width")?)) * (u.number(scale))))
                        / (2.0),
                ),
                Number(
                    ((u.number(h)) - ((u.number(u.get(big, "height")?)) * (u.number(scale))))
                        * (u.number(top)),
                ),
            ],
        )?;
        u.send(small, "draw", &[big, m, Null, Null, Null, Flag(true)])?;
        u.send(big, "dispose", &[])?;
        Ok(small)
    }

    fn render_class(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let level = Number(f64::from(u.int(Value::arg(args, 0))));
        let weather = Number(f64::from(u.int(Value::arg(args, 1))));
        u.send(
            u.class("survarium.rooms.MapPictures")?,
            "tile",
            &[level, weather],
        )
    }

    fn fit_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let smallest = Number(f64::from(u.int(Value::arg(args, 1))));

        let format = u.send(field, "getTextFormat", &[])?;
        let mut size = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(format, "size")?)))),
        ));

        while (u.compare(
            Number(
                (u.number(u.get(field, "textWidth")?))
                    * (u.number(u.plus(Number(1.0), u.get(this, "FIT_SPARE")?))),
            ),
            Number((u.number(u.get(field, "width")?)) - (4.0)),
            Comparison::Greater,
        )) && (u.compare(size, smallest, Comparison::Greater))
        {
            u.iteration()?;
            size = Number(f64::from(u.int(Number((u.number(size)) - 1.0))));
            u.set(format, "size", size)?;
            u.set(field, "defaultTextFormat", format)?;
            u.send(field, "setTextFormat", &[format])?;
        }
        if u.compare(
            u.get(field, "textWidth")?,
            Number((u.number(u.get(field, "width")?)) - (4.0)),
            Comparison::Greater,
        ) {
            u.send(this, "fitName", &[field, u.get(field, "text")?, u.text("")])?;
        }
        Ok(Undefined)
    }

    fn fit_alike(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let fields = Value::arg(args, 0);
        let smallest = Number(f64::from(u.int(Value::arg(args, 1))));
        let middle = Number(u.number(Value::arg(args, 2)));

        let mut field: Value;
        let mut format: Value;
        let mut size = Number(f64::from(u.int(u.get(u.class("int")?, "MAX_VALUE")?)));
        {
            let iteration_values = fields;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                field = u.at(iteration_values, key_of)?;
                u.send(this, "fitSize", &[field, smallest])?;
                size = Number(f64::from(u.int(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        size,
                        Number(f64::from(
                            u.int(u.get(u.send(field, "getTextFormat", &[])?, "size")?),
                        )),
                    ],
                )?)));
            }
        }
        {
            let iteration_values = fields;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                field = u.at(iteration_values, key_of)?;
                format = u.send(field, "getTextFormat", &[])?;
                u.set(format, "size", size)?;
                u.set(field, "defaultTextFormat", format)?;
                u.send(field, "setTextFormat", &[format])?;
                u.send(
                    u.class("survarium.rooms.Letters")?,
                    "onMiddle",
                    &[field, middle],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn fit_lines(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        let smaller = Number(f64::from(u.int(Value::arg(args, 2))));
        let middle = Number(u.number(Value::arg(args, 3)));
        let format: Value;

        u.set(field, "text", value)?;
        u.set(
            field,
            "wordWrap",
            u.set(
                field,
                "multiline",
                Flag(u.compare(
                    Number(
                        (u.number(u.get(field, "textWidth")?))
                            * (u.number(u.plus(Number(1.0), u.get(this, "FIT_SPARE")?))),
                    ),
                    Number((u.number(u.get(field, "width")?)) - (4.0)),
                    Comparison::Greater,
                )),
            )?,
        )?;
        if u.truth(u.get(field, "wordWrap")?) {
            format = u.send(field, "getTextFormat", &[])?;
            u.set(format, "size", smaller)?;
            u.send(field, "setTextFormat", &[format])?;
        }
        u.set(
            field,
            "height",
            u.plus(u.get(field, "textHeight")?, Number(6.0)),
        )?;
        let line_h =
            Number((u.number(u.get(field, "textHeight")?)) / (u.number(u.get(field, "numLines")?)));
        u.send(
            u.class("survarium.rooms.Letters")?,
            "onMiddle",
            &[
                field,
                Number(
                    (u.number(middle))
                        - (((u.number(line_h)) * ((u.number(u.get(field, "numLines")?)) - (1.0)))
                            / (2.0)),
                ),
            ],
        )?;
        Ok(Undefined)
    }

    fn fit_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let mut value = u.coerce(Value::arg(args, 1), Kind::String);
        let tail = u.coerce(Value::arg(args, 2), Kind::String);

        let mut mid: Value;
        let room = Number((u.number(u.get(field, "width")?)) - (4.0));
        u.set(field, "text", u.plus(value, tail))?;
        if u.compare(u.get(field, "textWidth")?, room, Comparison::LessEqual) {
            return Ok(Undefined);
        }
        if u.equals(
            u.send(
                value,
                "charAt",
                &[Number((u.number(u.get(value, "length")?)) - (1.0))],
            )?,
            u.get(this, "DOTS")?,
        ) {
            value = u.coerce(
                u.send(
                    value,
                    "substr",
                    &[
                        Number(0.0),
                        Number((u.number(u.get(value, "length")?)) - (1.0)),
                    ],
                )?,
                Kind::String,
            );
        }
        let mut low = Number(0.0);
        let mut high = Number(f64::from(u.int(u.get(value, "length")?)));

        while u.compare(low, high, Comparison::Less) {
            u.iteration()?;
            mid = Number(f64::from(u.int(Number(f64::from(u.int(Number(
                (u.number(u.add(&[low, high, Number(1.0)]))) / (2.0),
            )))))));
            u.set(
                field,
                "text",
                u.add(&[
                    u.send(value, "substr", &[Number(0.0), mid])?,
                    u.get(this, "DOTS")?,
                    tail,
                ]),
            )?;
            if u.compare(u.get(field, "textWidth")?, room, Comparison::LessEqual) {
                low = Number(f64::from(u.int(mid)));
            } else {
                high = Number(f64::from(u.int(Number((u.number(mid)) - (1.0)))));
            }
        }

        while (u.compare(low, Number(0.0), Comparison::Greater))
            && (u.equals(
                u.send(value, "charAt", &[Number((u.number(low)) - (1.0))])?,
                u.text(" "),
            ))
        {
            u.iteration()?;
            low = Number(f64::from(u.int(Number((u.number(low)) - 1.0))));
        }
        u.set(
            field,
            "text",
            u.add(&[
                u.send(value, "substr", &[Number(0.0), low])?,
                u.get(this, "DOTS")?,
                tail,
            ]),
        )?;
        Ok(Undefined)
    }

    fn places(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        Ok(Number(f64::from(u.int(
            if u.compare(
                Number(f64::from(u.int(u.get(room, "ownPlayers")?))),
                Number(0.0),
                Comparison::Greater,
            ) {
                Number(f64::from(u.int(u.get(room, "ownPlayers")?)))
            } else {
                Number((u.number(u.get(room, "size")?)) * (2.0))
            },
        ))))
    }

    fn occupied(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        let humans = Number(f64::from(u.int(Value::arg(args, 1))));
        if u.compare(
            Number(f64::from(u.int(u.get(room, "ownPlayers")?))),
            Number(0.0),
            Comparison::Greater,
        ) {
            return Ok(Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "max",
                &[u.send(this, "places", &[room])?, humans],
            )?))));
        }
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                Number((u.number(u.get(room, "size")?)) * (2.0)),
                u.plus(
                    humans,
                    Number(f64::from(u.int(u.get(room, "standingBots")?))),
                ),
            ],
        )?))))
    }

    fn fill(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        let humans = Number(f64::from(u.int(Value::arg(args, 1))));

        let bots = Number(f64::from(u.int(
            if u.compare(
                Number(f64::from(u.int(u.get(room, "ownPlayers")?))),
                Number(0.0),
                Comparison::Greater,
            ) {
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(0.0),
                        Number((u.number(u.send(this, "places", &[room])?)) - (u.number(humans))),
                    ],
                )?
            } else {
                Number(f64::from(u.int(u.get(room, "standingBots")?)))
            },
        )));
        Ok(u.coerce(
            u.add(&[
                humans,
                if u.compare(bots, Number(0.0), Comparison::Greater) {
                    u.add(&[u.text(" (+"), bots, u.text(")")])
                } else {
                    u.text("")
                },
                u.text(" / "),
                u.send(this, "places", &[room])?,
            ]),
            Kind::String,
        ))
    }

    fn bot_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let middle = Number(u.number(Value::arg(args, 2)));
        let w = Number(u.number(Value::arg(args, 3)));
        let size = Number(f64::from(u.int(Value::arg(args, 4))));
        let playing = Flag(u.truth(Value::arg(args, 5)));
        u.send(
            this,
            "rowText",
            &[
                box_,
                u.text("BOT"),
                x,
                middle,
                w,
                size,
                if u.truth(playing) {
                    u.get(u.class("survarium.rooms.RoomsLook")?, "GOLD")?
                } else {
                    u.get(u.class("survarium.rooms.RoomsLook")?, "LIGHT")?
                },
            ],
        )?;
        Ok(Undefined)
    }

    fn unfit_mark(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let x = Number(u.number(Value::arg(args, 1)));
        let middle = Number(u.number(Value::arg(args, 2)));
        let radius = Number(u.number(Value::arg(args, 3)));
        let size = Number(f64::from(u.int(Value::arg(args, 4))));

        let mark = u.construct(u.class("Sprite")?, &[])?;
        u.set(mark, "name", u.text("unfit:"))?;
        u.set(mark, "mouseEnabled", Flag(false))?;
        u.set(mark, "x", x)?;
        u.set(mark, "y", middle)?;
        u.send(
            u.get(mark, "graphics")?,
            "beginFill",
            &[
                u.get(u.class("survarium.rooms.RoomsLook")?, "RED")?,
                Number(1.0),
            ],
        )?;
        u.send(
            u.get(mark, "graphics")?,
            "drawCircle",
            &[Number(0.0), Number(0.0), radius],
        )?;
        u.send(u.get(mark, "graphics")?, "endFill", &[])?;
        u.send(
            this,
            "rowText",
            &[
                mark,
                u.text("!"),
                Number(-(u.number(radius))),
                Number(0.0),
                Number((2.0) * (u.number(radius))),
                size,
                Number(16777215.0),
                u.text("center"),
            ],
        )?;
        u.send(box_, "addChild", &[mark])?;
        Ok(Undefined)
    }

    fn member_colour(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let m = Value::arg(args, 0);
        Ok(Number(f64::from(u.int(if u.truth(u.get(m, "away")?) {
            Number(6188666.0)
        } else {
            if !u.equals(u.get(m, "fit")?, Number(0.0)) {
                u.get(this, "RED")?
            } else {
                if u.truth(u.get(m, "me")?) {
                    Number(16777215.0)
                } else {
                    if u.truth(u.get(m, "inMatch")?) {
                        u.get(this, "GOLD")?
                    } else {
                        u.get(this, "LIGHT")?
                    }
                }
            }
        }) as u32)))
    }

    fn mark_squads(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let members = Value::arg(args, 0);
        let marks = u.coerce(Value::arg(args, 1), Kind::String);

        let mut i = Number(0.0);
        while u.compare(i, u.get(members, "length")?, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(members, i)?,
                "squad",
                if u.compare(i, u.get(marks, "length")?, Comparison::Less) {
                    Number(f64::from(u.int(u.builtin(
                        Builtin::ParseInt,
                        &[u.send(marks, "charAt", &[i])?, Number(36.0)],
                    )?)))
                } else {
                    Number(0.0)
                },
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn our_squad(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let members = Value::arg(args, 0);

        let mut i = Number(0.0);
        while u.compare(i, u.get(members, "length")?, Comparison::Less) {
            u.iteration()?;
            if u.truth(u.get(u.at(members, i)?, "me")?) {
                return Ok(Number(f64::from(u.int(Number(f64::from(
                    u.int(u.get(u.at(members, i)?, "squad")?),
                ))))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(0.0))
    }

    fn squad_icon(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let box_ = Value::arg(args, 0);
        let name = Value::arg(args, 1);
        let squad = Number(f64::from(u.int(Value::arg(args, 2))));
        let ours = Flag(u.truth(Value::arg(args, 3)));
        let h = Number(u.number(Value::arg(args, 4)));

        if u.compare(squad, Number(0.0), Comparison::LessEqual) {
            return Ok(Undefined);
        }
        let kind = u.cast(
            u.at(
                u.get(u.class("survarium.rooms.RoomsLook")?, "SQUAD_ICONS")?,
                Number(
                    ((u.number(squad)) - (1.0))
                        % (u.number(u.path(
                            u.class("survarium.rooms.RoomsLook")?,
                            &["SQUAD_ICONS", "length"],
                        )?)),
                ),
            )?,
            u.class("Class")?,
        );
        let icon = u.construct(
            u.class("Bitmap")?,
            &[
                u.cast(u.construct(kind, &[])?, u.class("BitmapData")?),
                u.text("auto"),
                Flag(true),
            ],
        )?;
        let side = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                u.get(u.class("survarium.rooms.RoomsLook")?, "SQUAD_ICON_W")?,
                h,
            ],
        )?));
        u.set(icon, "width", side)?;
        u.set(icon, "height", side)?;
        u.set(
            icon,
            "x",
            Number(f64::from(u.int(u.add(&[
                u.get(name, "x")?,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        u.plus(u.get(name, "textWidth")?, Number(4.0)),
                        u.get(name, "width")?,
                    ],
                )?,
                Number(4.0),
            ])))),
        )?;
        u.set(
            icon,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (u.number(u.send(u.class("survarium.rooms.Letters")?, "middleOf", &[name])?))
                        - ((u.number(side)) / (2.0)),
                )],
            )?,
        )?;
        let tint = u.construct(u.class("ColorTransform")?, &[])?;
        u.set(
            tint,
            "color",
            if u.truth(ours) {
                u.get(u.class("survarium.rooms.RoomsLook")?, "OUR_SQUAD")?
            } else {
                u.get(u.class("survarium.rooms.RoomsLook")?, "OTHER_SQUAD")?
            },
        )?;
        u.set(u.get(icon, "transform")?, "colorTransform", tint)?;
        u.send(box_, "addChild", &[icon])?;
        Ok(Undefined)
    }

    fn click_sound(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "gameSound", &[Number(0.0)])?;
        Ok(Undefined)
    }

    fn game_sound(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("sound_play"), id],
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn on_wheel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.set(
            this,
            "_scrollPx",
            u.plus(
                u.get(this, "_scrollPx")?,
                if u.compare(u.get(e, "delta")?, Number(0.0), Comparison::Less) {
                    u.get(this, "_scrollStep")?
                } else {
                    Number(-(u.number(u.get(this, "_scrollStep")?)))
                },
            ),
        )?;
        u.send(this, "applyScroll", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GOLD", Number(14722638.0))?;
        u.set(this, "RED", Number(14701375.0))?;
        u.set(this, "REFUSED", Number(16747130.0))?;
        u.set(this, "YELLOW", Number(16765503.0))?;
        u.set(this, "YELLOW_HALF", Number(0.5))?;
        u.set(this, "YELLOW_GLOW", Number(0.16))?;
        u.set(
            this,
            "YELLOW_TINT",
            u.construct(
                u.class("ColorTransform")?,
                &[
                    Number(1.0),
                    Number(0.82),
                    Number(0.25),
                    Number(1.0),
                    Number(60.0),
                    Number(45.0),
                    Number(0.0),
                    Number(0.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "RED_TINT",
            u.construct(
                u.class("ColorTransform")?,
                &[
                    Number(1.0),
                    Number(0.3),
                    Number(0.25),
                    Number(1.0),
                    Number(70.0),
                    Number(0.0),
                    Number(0.0),
                    Number(0.0),
                ],
            )?,
        )?;
        u.set(this, "LIGHT", Number(15265522.0))?;
        u.set(this, "GREY", Number(9675695.0))?;
        u.set(this, "DIM", Number(6254716.0))?;
        u.set(this, "GREEN", Number(9425295.0))?;
        u.set(this, "HEAD_H", Number(38.0))?;
        u.set(this, "FOOT_H", Number(46.0))?;
        u.set(this, "FOOT_MIDDLE", Number(24.0))?;
        u.set(this, "BUTTON_H", Number(32.0))?;
        u.set(this, "INPUT_W", Number(70.0))?;
        u.set(this, "INPUT_H", Number(24.0))?;
        u.set(this, "BOX_H", Number(20.0))?;
        u.set(this, "DOTS", u.text("…"))?;
        u.set(this, "FIT_SPARE", Number(0.05))?;
        u.set(this, "_renders", u.record(&[]))?;
        u.set(this, "SQUAD_ICON_W", Number(16.0))?;
        u.set(this, "OUR_SQUAD", Number(11790999.0))?;
        u.set(this, "OTHER_SQUAD", Number(10321495.0))?;
        u.set(
            this,
            "SQUAD_ICONS",
            u.list(&[
                u.class("SquadIcon1")?,
                u.class("SquadIcon2")?,
                u.class("SquadIcon3")?,
                u.class("SquadIcon4")?,
                u.class("SquadIcon5")?,
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let content = Value::arg(args, 0);
        let backdrop = Value::arg(args, 1);
        let font = u.coerce(Value::arg(args, 2), Kind::String);
        let bold = Value::arg(args, 3);
        u.set(this, "_w", Number(900.0))?;
        u.set(this, "_h", Number(500.0))?;
        u.set(this, "_scrollTop", Number(0.0))?;
        u.set(this, "_scrollViewH", Number(0.0))?;
        u.set(this, "_scrollTotal", Number(0.0))?;
        u.set(this, "_scrollBarX", Number(0.0))?;
        u.set(this, "_scrollPx", Number(0.0))?;
        u.set(this, "_scrollGrab", Number(0.0))?;
        u.set(this, "_scrollStep", Number(60.0))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "_content", content)?;
        u.set(
            this,
            "presses",
            u.construct(u.class("survarium.rooms.Presses")?, &[content])?,
        )?;
        u.set(this, "_backdrop", backdrop)?;
        u.set(this, "_font", font)?;
        u.set(this, "_bold", bold)?;
        Ok(Undefined)
    }
}

pub mod rooms_room {
    use super::*;
    pub const ROOMS_ROOM: Panel = Panel {
        name: "survarium.rooms.RoomsRoom",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ALERT_SECS", Kind::Int),
            Field("TEAM_HEAD", Kind::Int),
            Field("CHIP_W", Kind::Int),
            Field("CARD_GAP", Kind::Int),
            Field("CARD_NAME_SMALLEST", Kind::Int),
            Field("CARD_MODE_SMALLEST", Kind::Int),
            Field("CARD_COLUMNS", Kind::Int),
            Field("CARD_ROW_GAP", Kind::Int),
            Field("CARD_PICTURE_TOP", Kind::Number),
            Field("TAG_H", Kind::Int),
            Field("MAP_LINE", Kind::Number),
            Field("WEATHER_LINE", Kind::Number),
            Field("NEXT_LINE", Kind::Number),
            Field("GRID_MAP_LINE", Kind::Number),
            Field("GRID_WEATHER_LINE", Kind::Number),
            Field("GRID_NEXT_LINE", Kind::Number),
            Field("GRID_EMBLEM_H", Kind::Int),
            Field("INFO_LINE", Kind::Number),
            Field("BANNER_Y", Kind::Number),
            Field("BANNER_H", Kind::Number),
            Field("HINT_LINE", Kind::Number),
            Field("PLAYED_LINE", Kind::Number),
            Field("PLAYERS_H", Kind::Number),
            Method("voteEmblems", vote_emblems),
        ],
        instance: &[
            Field("win", Kind::Reference),
            Field("look", Kind::Reference),
            Field("_banner", Kind::Reference),
            Field("_bannerLabel", Kind::Reference),
            Field("_bannerHint", Kind::Reference),
            Field("_bannerMap", Kind::Reference),
            Field("_alerted", Kind::Boolean),
            Field("_roomHits", Kind::Reference),
            Method("render", render),
            Method("memberRow", member_row),
            Method("chip", chip),
            Method("onKickAt", on_kick_at),
            Method("onMoveAt", on_move_at),
            Method("teamOf", team_of),
            Method("startsByOwner", starts_by_owner),
            Method("myFit", my_fit),
            Method("alertNear", alert_near),
            Method("banner", banner),
            Method("hint", hint),
            Method("onLeave", on_leave),
            Method("onJoinMatch", on_join_match),
            Method("onStart", on_start),
            Method("onSwitch", on_switch),
            Method("ballot", ballot),
            Method("voteCard", vote_card),
            Method("voteBadge", vote_badge),
            Method("onVote", on_vote),
            Method("onKick", on_kick),
            Method("wholeName", whole_name),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let hint: Value;

        let col_w: Value;
        let row_h: Value;
        let mut m: Value;
        let per_team: Value;
        let down: Value;
        let rule: Value;
        let moving: Value;
        let mut t: Value;
        let mut k: Value;

        let to: Value;
        let made: Value;
        let room_w: Value;
        let fy: Value;
        let room = u.path(this, &["win", "_room"])?;
        let own = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(room, "ownPlayers")?)))),
        ));
        let count = u.coerce(
            if u.compare(own, Number(0.0), Comparison::Greater) {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[u.text("st_srp_pvb_players"), own],
                )?
            } else {
                if u.truth(u.send(
                    u.class("survarium.constants.RoomKind")?,
                    "isPrivate",
                    &[u.get(room, "kind")?],
                )?) {
                    u.text("")
                } else {
                    u.send(
                        u.class("survarium.rooms.RoomsText")?,
                        "teamSize",
                        &[u.get(room, "size")?],
                    )?
                }
            },
            Kind::String,
        );
        let info = u.coerce(
            u.add(&[
                u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_level")])?,
                u.text(" "),
                u.string(u.send(
                    u.class("survarium.Util")?,
                    "equipmentLevel",
                    &[u.get(room, "level")?],
                )?),
                if u.truth(u.send(
                    u.class("survarium.constants.RoomKind")?,
                    "isPrivate",
                    &[u.get(room, "kind")?],
                )?) {
                    u.text("")
                } else {
                    u.add(&[
                        u.text("  ·  "),
                        u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_max")])?,
                        u.text(" "),
                        u.send(u.get(this, "win")?, "levelText", &[u.get(room, "max")?])?,
                    ])
                },
                if !u.equals(count, u.text("")) {
                    u.plus(u.text("  ·  "), count)
                } else {
                    u.text("")
                },
                u.send(
                    u.send(
                        u.list(&[u.text("")]),
                        "concat",
                        &[u.send(
                            u.class("survarium.constants.RoomKind")?,
                            "marks",
                            &[u.get(room, "kind")?],
                        )?],
                    )?,
                    "join",
                    &[u.text("  ·  ")],
                )?,
            ]),
            Kind::String,
        );
        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                u.path(this, &["look", "_content"])?,
                info,
                Number(16.0),
                u.get(u.class("survarium.rooms.RoomsRoom")?, "INFO_LINE")?,
                Number((u.number(u.path(this, &["look", "_w"])?)) - (32.0)),
                Number(15.0),
                Number(9675695.0),
            ],
        )?;
        let band = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(band, "graphics")?,
            "beginFill",
            &[
                if u.equals(u.get(room, "phase")?, Number(0.0)) {
                    Number(658962.0)
                } else {
                    Number(3942412.0)
                },
                Number(0.85),
            ],
        )?;
        u.send(
            u.get(band, "graphics")?,
            "drawRect",
            &[
                Number(1.0),
                u.get(u.class("survarium.rooms.RoomsRoom")?, "BANNER_Y")?,
                Number((u.number(u.path(this, &["look", "_w"])?)) - (2.0)),
                u.get(u.class("survarium.rooms.RoomsRoom")?, "BANNER_H")?,
            ],
        )?;
        u.send(u.get(band, "graphics")?, "endFill", &[])?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[band])?;
        let middle = Number(u.number(u.plus(
            u.get(u.class("survarium.rooms.RoomsRoom")?, "BANNER_Y")?,
            Number((u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "BANNER_H")?)) / (2.0)),
        )));
        u.set(
            this,
            "_bannerLabel",
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.text(""),
                    Number(16.0),
                    middle,
                    Number(300.0),
                    Number(15.0),
                    Number(9675695.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "_banner",
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.text(""),
                    Number(260.0),
                    middle,
                    Number(200.0),
                    Number(30.0),
                    if u.equals(u.get(room, "phase")?, Number(0.0)) {
                        Number(15265522.0)
                    } else {
                        Number(14722638.0)
                    },
                ],
            )?,
        )?;
        let playing = Flag(u.equals(u.get(room, "phase")?, Number(2.0)));
        u.set(
            this,
            "_bannerHint",
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.text(""),
                    Number(440.0),
                    if u.truth(playing) {
                        u.plus(
                            middle,
                            u.get(u.class("survarium.rooms.RoomsRoom")?, "HINT_LINE")?,
                        )
                    } else {
                        middle
                    },
                    Number((u.number(u.path(this, &["look", "_w"])?)) - (456.0)),
                    Number(15.0),
                    Number(9675695.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "_bannerMap",
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    u.path(this, &["look", "_content"])?,
                    u.text(""),
                    Number(440.0),
                    u.plus(
                        middle,
                        u.get(u.class("survarium.rooms.RoomsRoom")?, "PLAYED_LINE")?,
                    ),
                    Number((u.number(u.path(this, &["look", "_w"])?)) - (456.0)),
                    Number(13.0),
                    Number(15265522.0),
                ],
            )?,
        )?;
        u.send(this, "banner", &[])?;
        let y = Number(u.number(u.send(this, "ballot", &[room])?));
        let panel = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(panel, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(2503228.0)],
        )?;
        u.send(
            u.get(panel, "graphics")?,
            "beginFill",
            &[Number(527376.0), Number(0.78)],
        )?;
        u.send(
            u.get(panel, "graphics")?,
            "drawRect",
            &[
                Number(16.0),
                y,
                Number((u.number(u.path(this, &["look", "_w"])?)) - (32.0)),
                Number(
                    (((u.number(u.path(this, &["look", "_h"])?)) - (46.0)) - (u.number(y))) - (8.0),
                ),
            ],
        )?;
        u.send(u.get(panel, "graphics")?, "endFill", &[])?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[panel])?;
        let players = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                u.path(this, &["look", "_content"])?,
                u.send(
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_players")],
                    )?,
                    "toUpperCase",
                    &[],
                )?,
                Number(28.0),
                u.plus(
                    y,
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "PLAYERS_H")?))
                            / (2.0),
                    ),
                ),
                Number(140.0),
                Number(15.0),
                Number(15265522.0),
            ],
        )?;
        let arranged = Flag(u.truth({
            let test = {
                let test = u.send(
                    u.class("survarium.constants.RoomKind")?,
                    "isPrivate",
                    &[u.get(room, "kind")?],
                )?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.get(room, "teams")?.missing())
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(own, Number(0.0), Comparison::LessEqual))
            }
        }));
        let mut roster = u.coerce(
            u.send(
                u.class("survarium.rooms.RoomsLook")?,
                "fill",
                &[room, u.path(room, &["members", "length"])?],
            )?,
            Kind::String,
        );
        if u.truth(arranged) {
            hint = u.coerce(
                if !(u.truth(u.get(room, "owner")?)) {
                    u.text("st_srp_rooms_teams_member")
                } else {
                    if u.equals(u.get(room, "phase")?, Number(0.0)) {
                        u.text("st_srp_rooms_teams_owner")
                    } else {
                        u.text("st_srp_rooms_teams_later")
                    }
                },
                Kind::String,
            );
            roster = u.coerce(
                u.plus(
                    roster,
                    u.plus(
                        u.text("   ·   "),
                        u.send(u.get(this, "win")?, "say", &[hint])?,
                    ),
                ),
                Kind::String,
            );
        }
        u.send(
            u.get(this, "look")?,
            "textBeside",
            &[
                players,
                roster,
                Number(160.0),
                Number((u.number(u.path(this, &["look", "_w"])?)) - (200.0)),
                Number(14.0),
                Number(9675695.0),
            ],
        )?;
        u.send(
            u.get(this, "look")?,
            "line",
            &[
                u.path(this, &["look", "_content"])?,
                Number(17.0),
                u.plus(
                    y,
                    u.get(u.class("survarium.rooms.RoomsRoom")?, "PLAYERS_H")?,
                ),
                Number((u.number(u.path(this, &["look", "_w"])?)) - (34.0)),
            ],
        )?;
        let inner = u.construct(u.class("Sprite")?, &[])?;
        u.set(inner, "x", Number(28.0))?;
        u.set(
            inner,
            "y",
            u.add(&[
                y,
                u.get(u.class("survarium.rooms.RoomsRoom")?, "PLAYERS_H")?,
                Number(2.0),
            ]),
        )?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[inner])?;
        let slots = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                u.send(u.class("survarium.rooms.RoomsLook")?, "places", &[room])?,
                u.path(room, &["members", "length"])?,
            ],
        )?)));
        if u.truth(arranged) {
            col_w =
                Number((((u.number(u.path(this, &["look", "_w"])?)) - (32.0)) - (24.0)) / (4.0));
            per_team = Number(f64::from(
                u.int(Number(f64::from(u.int(Number((u.number(slots)) / (2.0)))))),
            ));
            down = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "ceil",
                &[Number((u.number(per_team)) / (2.0))],
            )?)));
            row_h = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "min",
                &[
                    Number(30.0),
                    Number(f64::from(u.int(Number(
                        ((((((u.number(u.path(this, &["look", "_h"])?)) - (46.0))
                            - (u.number(y)))
                            - (8.0))
                            - (46.0))
                            - (u.number(
                                u.get(u.class("survarium.rooms.RoomsRoom")?, "TEAM_HEAD")?,
                            )))
                            / (u.number(down)),
                    )))),
                ],
            )?)));
            rule = u.construct(u.class("Shape")?, &[])?;
            u.send(
                u.get(rule, "graphics")?,
                "beginFill",
                &[Number(2503228.0), Number(1.0)],
            )?;
            u.send(
                u.get(rule, "graphics")?,
                "drawRect",
                &[
                    Number(((2.0) * (u.number(col_w))) - (6.0)),
                    Number(0.0),
                    Number(1.0),
                    u.plus(
                        u.get(u.class("survarium.rooms.RoomsRoom")?, "TEAM_HEAD")?,
                        Number((u.number(down)) * (u.number(row_h))),
                    ),
                ],
            )?;
            u.send(u.get(rule, "graphics")?, "endFill", &[])?;
            u.send(inner, "addChild", &[rule])?;
            moving = Flag(u.truth({
                let test = u.get(room, "owner")?;
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.get(room, "phase")?, Number(0.0)))
                }
            }));
            t = Number(0.0);
            while u.compare(t, Number(2.0), Comparison::Less) {
                u.iteration()?;
                k = Number(0.0);
                m = Number(0.0);
                while u.compare(m, u.path(room, &["members", "length"])?, Comparison::Less) {
                    u.iteration()?;
                    if !u.equals(u.send(this, "teamOf", &[m])?, t) {
                        m = Number(f64::from(u.int(Number((u.number(m)) + 1.0))));
                        continue;
                    }
                    u.send(
                        this,
                        "memberRow",
                        &[
                            inner,
                            room,
                            m,
                            Number(
                                (u.number(u.plus(
                                    Number((2.0) * (u.number(t))),
                                    Number(f64::from(
                                        u.int(Number((u.number(k)) / (u.number(down)))),
                                    )),
                                ))) * (u.number(col_w)),
                            ),
                            u.plus(
                                u.get(u.class("survarium.rooms.RoomsRoom")?, "TEAM_HEAD")?,
                                Number(((u.number(k)) % (u.number(down))) * (u.number(row_h))),
                            ),
                            col_w,
                            row_h,
                            if u.truth(moving) {
                                if u.equals(t, Number(0.0)) {
                                    u.text("»")
                                } else {
                                    u.text("«")
                                }
                            } else {
                                Null
                            },
                        ],
                    )?;
                    k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
                    m = Number(f64::from(u.int(Number((u.number(m)) + 1.0))));
                }
                u.send(
                    u.get(this, "look")?,
                    "text",
                    &[
                        inner,
                        u.add(&[
                            u.send(
                                u.send(
                                    u.get(this, "win")?,
                                    "say",
                                    &[if u.equals(t, Number(0.0)) {
                                        u.text("st_srp_rooms_team_1")
                                    } else {
                                        u.text("st_srp_rooms_team_2")
                                    }],
                                )?,
                                "toUpperCase",
                                &[],
                            )?,
                            u.text("   "),
                            k,
                            u.text(" / "),
                            per_team,
                        ]),
                        u.plus(
                            Number(((2.0) * (u.number(t))) * (u.number(col_w))),
                            Number(34.0),
                        ),
                        Number(0.0),
                        Number(((2.0) * (u.number(col_w))) - (50.0)),
                        Number(13.0),
                        Number(14722638.0),
                    ],
                )?;
                if u.compare(k, per_team, Comparison::Less) {
                    u.send(
                        u.get(this, "look")?,
                        "rowText",
                        &[
                            inner,
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "format",
                                &[
                                    u.text("st_srp_rooms_open_slots"),
                                    Number((u.number(per_team)) - (u.number(k))),
                                ],
                            )?,
                            u.plus(
                                Number(
                                    (u.number(u.plus(
                                        Number((2.0) * (u.number(t))),
                                        Number(f64::from(
                                            u.int(Number((u.number(k)) / (u.number(down)))),
                                        )),
                                    ))) * (u.number(col_w)),
                                ),
                                Number(34.0),
                            ),
                            u.add(&[
                                u.get(u.class("survarium.rooms.RoomsRoom")?, "TEAM_HEAD")?,
                                Number(((u.number(k)) % (u.number(down))) * (u.number(row_h))),
                                Number(f64::from(u.int(Number((u.number(row_h)) / (2.0))))),
                            ]),
                            Number((u.number(col_w)) - (50.0)),
                            Number(16.0),
                            Number(5069927.0),
                        ],
                    )?;
                }
                t = Number(f64::from(u.int(Number((u.number(t)) + 1.0))));
            }
        } else {
            col_w =
                Number((((u.number(u.path(this, &["look", "_w"])?)) - (32.0)) - (24.0)) / (4.0));
            row_h = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "min",
                &[
                    Number(34.0),
                    Number(f64::from(u.int(Number(
                        (((((u.number(u.path(this, &["look", "_h"])?)) - (46.0)) - (u.number(y)))
                            - (8.0))
                            - (46.0))
                            / (u.number(u.send(
                                u.class("Math")?,
                                "ceil",
                                &[Number((u.number(slots)) / (4.0))],
                            )?)),
                    )))),
                ],
            )?)));
            m = Number(0.0);
            while u.compare(m, slots, Comparison::Less) {
                u.iteration()?;
                u.send(
                    this,
                    "memberRow",
                    &[
                        inner,
                        room,
                        m,
                        Number(((u.number(m)) % (4.0)) * (u.number(col_w))),
                        Number(
                            (f64::from(u.int(Number((u.number(m)) / (4.0))))) * (u.number(row_h)),
                        ),
                        col_w,
                        row_h,
                        Null,
                    ],
                )?;
                m = Number(f64::from(u.int(Number((u.number(m)) + 1.0))));
            }
        }
        let buttons = u.list(&[u.list(&[
            u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_leave")])?,
            u.get(this, "onLeave")?,
            Null,
        ])]);
        if u.truth(u.send(this, "startsByOwner", &[])?) {
            u.send(
                buttons,
                "push",
                &[u.list(&[
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_start_match")],
                    )?,
                    u.get(this, "onStart")?,
                    Null,
                ])],
            )?;
        }
        if u.compare(
            u.get(room, "joinIn")?,
            Number(0.0),
            Comparison::GreaterEqual,
        ) {
            u.send(
                buttons,
                "push",
                &[u.list(&[
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_join_match")],
                    )?,
                    u.get(this, "onJoinMatch")?,
                    Null,
                ])],
            )?;
        }
        if !u.get(room, "switchTo")?.missing() {
            to = u.get(room, "switchTo")?;
            u.send(
                buttons,
                "push",
                &[u.list(&[
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_switch_to")],
                    )?,
                    u.get(this, "onSwitch")?,
                    to,
                ])],
            )?;
            made = u.send(u.get(this, "look")?, "footer", &[buttons])?;
            if u.compare(u.get(buttons, "length")?, Number(3.0), Comparison::Less) {
                room_w = Number((u.number(u.get(u.at(made, Number(0.0))?, "x")?)) - (28.0));
                fy = Number((u.number(u.path(this, &["look", "_h"])?)) - (46.0));
                u.send(
                    u.get(this, "look")?,
                    "text",
                    &[
                        u.path(this, &["look", "_content"])?,
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "format",
                            &[
                                u.text("st_srp_rooms_switch_why"),
                                u.send(
                                    u.class("survarium.Util")?,
                                    "equipmentLevel",
                                    &[u.get(to, "max")?],
                                )?,
                            ],
                        )?,
                        Number(16.0),
                        u.plus(fy, Number(5.0)),
                        room_w,
                        Number(13.0),
                        Number(14722638.0),
                    ],
                )?;
                u.send(
                    u.get(this, "look")?,
                    "text",
                    &[
                        u.path(this, &["look", "_content"])?,
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "format",
                            &[
                                u.text("st_srp_rooms_switch_who"),
                                u.get(to, "name")?,
                                u.add(&[
                                    u.get(to, "players")?,
                                    u.text(" / "),
                                    Number((u.number(u.get(to, "size")?)) * (2.0)),
                                ]),
                            ],
                        )?,
                        Number(16.0),
                        u.plus(fy, Number(24.0)),
                        room_w,
                        Number(12.0),
                        Number(9675695.0),
                    ],
                )?;
            }
        } else {
            u.send(u.get(this, "look")?, "footer", &[buttons])?;
        }
        Ok(Undefined)
    }

    fn member_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let inner = Value::arg(args, 0);
        let room = Value::arg(args, 1);
        let m = Number(f64::from(u.int(Value::arg(args, 2))));
        let mx = Number(u.number(Value::arg(args, 3)));
        let my = Number(u.number(Value::arg(args, 4)));
        let col_w = Number(u.number(Value::arg(args, 5)));
        let row_h = Number(f64::from(u.int(Value::arg(args, 6))));
        let move_ = u.coerce(Value::arg(args, 7), Kind::String);

        let ch: Value;
        let cy: Value;
        let member = if u.compare(m, u.path(room, &["members", "length"])?, Comparison::Less) {
            u.at(u.get(room, "members")?, m)?
        } else {
            Null
        };
        let middle = Number(u.number(u.plus(
            my,
            Number(f64::from(u.int(Number((u.number(row_h)) / (2.0))))),
        )));
        let under = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(under, "graphics")?,
            "beginFill",
            &[Number(1712939.0), Number(1.0)],
        )?;
        u.send(
            u.get(under, "graphics")?,
            "drawRect",
            &[
                mx,
                Number((u.number(u.plus(my, row_h))) - (1.0)),
                Number((u.number(col_w)) - (10.0)),
                Number(1.0),
            ],
        )?;
        u.send(u.get(under, "graphics")?, "endFill", &[])?;
        u.send(inner, "addChild", &[under])?;
        if member.missing() {
            if u.compare(
                m,
                u.send(
                    u.class("survarium.rooms.RoomsLook")?,
                    "occupied",
                    &[room, u.path(room, &["members", "length"])?],
                )?,
                Comparison::Less,
            ) {
                u.send(
                    u.get(this, "look")?,
                    "botSlot",
                    &[
                        inner,
                        u.plus(mx, Number(34.0)),
                        middle,
                        Number((u.number(col_w)) - (50.0)),
                        Number(16.0),
                        Flag(u.equals(u.get(room, "phase")?, Number(2.0))),
                    ],
                )?;
            } else {
                u.send(
                    u.get(this, "look")?,
                    "rowText",
                    &[
                        inner,
                        u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_open")])?,
                        u.plus(mx, Number(34.0)),
                        middle,
                        Number((u.number(col_w)) - (50.0)),
                        Number(16.0),
                        Number(5069927.0),
                    ],
                )?;
            }
            return Ok(Undefined);
        }
        let hit_area = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(hit_area, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.get(hit_area, "graphics")?,
            "drawRect",
            &[mx, my, Number((u.number(col_w)) - (10.0)), row_h],
        )?;
        u.send(u.get(hit_area, "graphics")?, "endFill", &[])?;
        u.send(inner, "addChild", &[hit_area])?;
        u.send(
            u.get(this, "_roomHits")?,
            "push",
            &[u.record(&[
                ("control", hit_area),
                ("name", u.get(member, "name")?),
                ("place", m),
                ("how", Number(4294967044.0)),
                (
                    "player",
                    u.plus(
                        m,
                        Number((20.0) * ((f64::from(u.int(u.get(room, "serial")?))) % (495.0))),
                    ),
                ),
            ])],
        )?;
        let mut name_x = Number(u.number(u.plus(mx, Number(34.0))));
        if !u.equals(u.get(member, "fit")?, Number(0.0)) {
            u.send(
                u.get(this, "look")?,
                "unfitMark",
                &[
                    inner,
                    u.plus(mx, Number(40.0)),
                    middle,
                    Number(7.0),
                    Number(12.0),
                ],
            )?;
            name_x = Number(u.number(u.plus(mx, Number(52.0))));
        }
        let buttons = Number(f64::from(u.int(u.plus(
            if !move_.missing() {
                Number(1.0)
            } else {
                Number(0.0)
            },
            if ((u.truth(u.get(room, "owner")?))
                && (u.truth(u.send(
                    u.class("survarium.constants.RoomKind")?,
                    "isPrivate",
                    &[u.get(room, "kind")?],
                )?)))
                && (!(u.truth(u.get(member, "me")?)))
            {
                Number(1.0)
            } else {
                Number(0.0)
            },
        ))));
        let icon_w = Number(u.number(
            if u.compare(u.get(member, "squad")?, Number(0.0), Comparison::Greater) {
                u.plus(Number(16.0), Number(8.0))
            } else {
                Number(0.0)
            },
        ));
        let name_field = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                inner,
                u.text(""),
                name_x,
                middle,
                Number(
                    ((((u.number(col_w)) - (46.0))
                        - ((34.0)
                            * (u.number(u.send(
                                u.class("Math")?,
                                "max",
                                &[Number(1.0), buttons],
                            )?))))
                        - (((u.number(name_x)) - (u.number(mx))) - (34.0)))
                        - (u.number(icon_w)),
                ),
                Number(16.0),
                u.send(
                    u.class("survarium.rooms.RoomsLook")?,
                    "memberColour",
                    &[member],
                )?,
            ],
        )?;
        u.send(
            u.class("survarium.rooms.RoomsLook")?,
            "fitName",
            &[
                name_field,
                u.get(member, "name")?,
                if (u.truth(u.get(member, "owner")?))
                    && (u.truth(u.send(
                        u.class("survarium.constants.RoomKind")?,
                        "isPrivate",
                        &[u.get(room, "kind")?],
                    )?))
                {
                    u.add(&[
                        u.text("  ("),
                        u.send(
                            u.get(this, "win")?,
                            "say",
                            &[u.text("st_srp_rooms_owner_tag")],
                        )?,
                        u.text(")"),
                    ])
                } else {
                    u.text("")
                },
            ],
        )?;
        u.send(
            u.get(this, "look")?,
            "textBeside",
            &[
                name_field,
                u.string(u.send(
                    u.class("survarium.Util")?,
                    "equipmentLevel",
                    &[u.get(member, "gear")?],
                )?),
                mx,
                Number(26.0),
                Number(14.0),
                if u.equals(u.get(member, "fit")?, Number(2.0)) {
                    Number(14701375.0)
                } else {
                    Number(6254716.0)
                },
                u.text("right"),
            ],
        )?;
        u.send(
            u.get(this, "look")?,
            "squadIcon",
            &[
                inner,
                name_field,
                u.get(member, "squad")?,
                Flag(u.equals(
                    u.get(member, "squad")?,
                    u.send(
                        u.class("survarium.rooms.RoomsLook")?,
                        "ourSquad",
                        &[u.get(room, "members")?],
                    )?,
                )),
                Number(16.0),
            ],
        )?;
        let mut bx = Number((u.number(u.plus(mx, col_w))) - (44.0));
        if (u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "isPrivate",
            &[u.get(room, "kind")?],
        )?)) && (!u.get(room, "teams")?.missing())
        {
            ch = Number(f64::from(u.int(Number(
                (2.0)
                    * (f64::from(u.int(Number(
                        (u.number(u.send(
                            u.class("Math")?,
                            "min",
                            &[Number(22.0), Number((u.number(row_h)) - (4.0))],
                        )?)) / (2.0),
                    )))),
            ))));
            cy = Number((u.number(middle)) - ((u.number(ch)) / (2.0)));
            bx = Number(
                ((u.number(u.plus(mx, col_w))) - (10.0))
                    - (u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "CHIP_W")?)),
            );
            if (u.truth(u.get(room, "owner")?)) && (!(u.truth(u.get(member, "me")?))) {
                u.send(
                    this,
                    "chip",
                    &[inner, u.text("×"), bx, cy, ch, u.get(this, "onKickAt")?, m],
                )?;
            }
            if !move_.missing() {
                u.send(
                    this,
                    "chip",
                    &[
                        inner,
                        move_,
                        Number(
                            ((u.number(bx))
                                - (u.number(
                                    u.get(u.class("survarium.rooms.RoomsRoom")?, "CHIP_W")?,
                                )))
                                - (4.0),
                        ),
                        cy,
                        ch,
                        u.get(this, "onMoveAt")?,
                        m,
                    ],
                )?;
            }
            return Ok(Undefined);
        }
        if ((u.truth(u.get(room, "owner")?))
            && (u.truth(u.send(
                u.class("survarium.constants.RoomKind")?,
                "isPrivate",
                &[u.get(room, "kind")?],
            )?)))
            && (!(u.truth(u.get(member, "me")?)))
        {
            u.send(
                u.get(this, "look")?,
                "button",
                &[
                    inner,
                    u.text("×"),
                    bx,
                    Number((u.number(middle)) - (14.0)),
                    Number(30.0),
                    u.get(this, "onKick")?,
                    m,
                    Number(28.0),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn chip_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(u.class("survarium.rooms.RoomsLook")?, "clickSound", &[])?;
        u.send(outer, "act", &[u.get(outer, "m")?])?;
        Ok(Undefined)
    }

    fn chip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("act", Value::arg(args, 5)),
            ("m", Number(f64::from(u.int(Value::arg(args, 6))))),
        ]);
        let inner = Value::arg(args, 0);
        let label = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(u.number(Value::arg(args, 2)));
        let y = Number(u.number(Value::arg(args, 3)));
        let h = Number(f64::from(u.int(Value::arg(args, 4))));

        let box_ = u.construct(u.class("Sprite")?, &[])?;
        u.set(box_, "x", x)?;
        u.set(box_, "y", y)?;
        u.send(
            u.get(box_, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(3819604.0)],
        )?;
        u.send(
            u.get(box_, "graphics")?,
            "beginFill",
            &[Number(988442.0), Number(1.0)],
        )?;
        u.send(
            u.get(box_, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.rooms.RoomsRoom")?, "CHIP_W")?,
                h,
            ],
        )?;
        u.send(u.get(box_, "graphics")?, "endFill", &[])?;
        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                box_,
                label,
                Number(0.0),
                Number((u.number(h)) / (2.0)),
                u.get(u.class("survarium.rooms.RoomsRoom")?, "CHIP_W")?,
                Number(14.0),
                Number(14722638.0),
                u.text("center"),
            ],
        )?;
        u.set(box_, "name", u.plus(label, u.get(scope, "m")?))?;
        u.send(
            u.path(this, &["look", "presses"])?,
            "add",
            &[box_, u.bind(scope, chip_callback)],
        )?;
        u.send(inner, "addChild", &[box_])?;
        Ok(Undefined)
    }

    fn on_kick_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let m = Number(f64::from(u.int(Value::arg(args, 0))));
        if !u.path(this, &["win", "_room"])?.missing() {
            u.send(
                u.get(this, "win")?,
                "ask",
                &[
                    u.add(&[
                        u.get(u.class("survarium.rooms.RoomsWire")?, "KICK")?,
                        m,
                        Number(
                            (20.0)
                                * ((f64::from(u.int(u.path(this, &["win", "_room", "serial"])?)))
                                    % (495.0)),
                        ),
                    ]),
                    Number(1.0),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_move_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let m = Number(f64::from(u.int(Value::arg(args, 0))));
        if !u.path(this, &["win", "_room"])?.missing() {
            u.send(
                u.get(this, "win")?,
                "ask",
                &[
                    u.add(&[
                        u.get(u.class("survarium.rooms.RoomsWire")?, "MOVE")?,
                        m,
                        Number(
                            (20.0)
                                * ((f64::from(u.int(u.path(this, &["win", "_room", "serial"])?)))
                                    % (495.0)),
                        ),
                    ]),
                    Number(1.0),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn team_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let m = Number(f64::from(u.int(Value::arg(args, 0))));

        let teams = u.coerce(
            if (!u.path(this, &["win", "_room"])?.missing())
                && (!u.path(this, &["win", "_room", "teams"])?.missing())
            {
                u.path(this, &["win", "_room", "teams"])?
            } else {
                u.text("")
            },
            Kind::String,
        );
        Ok(Number(f64::from(u.int(
            if u.equals(u.send(teams, "charAt", &[m])?, u.text("1")) {
                Number(1.0)
            } else {
                Number(0.0)
            },
        ))))
    }

    fn starts_by_owner(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let room = u.path(this, &["win", "_room"])?;
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = Flag(!room.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        u.send(
                            u.class("survarium.constants.RoomKind")?,
                            "isPrivate",
                            &[u.get(room, "kind")?],
                        )?
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    u.get(room, "owner")?
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(room, "phase")?, Number(0.0)))
            }
        })))
    }

    fn my_fit(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        if !u.path(this, &["win", "_room"])?.missing() {
            i = Number(0.0);
            while u.compare(
                i,
                u.path(this, &["win", "_room", "members", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if u.truth(u.get(u.at(u.path(this, &["win", "_room", "members"])?, i)?, "me")?) {
                    return Ok(Number(f64::from(u.int(u.get(
                        u.at(u.path(this, &["win", "_room", "members"])?, i)?,
                        "fit",
                    )?))));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        Ok(Number(0.0))
    }

    fn alert_near(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((u.path(this, &["win", "_room"])?.missing())
            || (!u.equals(u.path(this, &["win", "_room", "phase"])?, Number(3.0))))
            || (u.truth(u.get(this, "_alerted")?))
        {
            return Ok(Undefined);
        }
        let left = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["win", "_room", "secs"])?))
                - (f64::from(u.int(Number(
                    ((u.number(u.builtin(Builtin::Time, &[])?))
                        - (u.number(u.path(this, &["win", "_roomAt"])?)))
                        / (1000.0),
                )))),
        ))));
        if u.compare(
            left,
            u.get(u.class("survarium.rooms.RoomsRoom")?, "ALERT_SECS")?,
            Comparison::LessEqual,
        ) {
            u.set(this, "_alerted", Flag(true))?;
            u.send(
                u.class("survarium.rooms.RoomsLook")?,
                "gameSound",
                &[Number(6.0)],
            )?;
        }
        Ok(Undefined)
    }

    fn banner(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let e: Value;
        let played: Value;
        let played_mode: Value;
        let why: Value;
        if ((u.path(this, &["win", "_room"])?.missing()) || (u.get(this, "_banner")?.missing()))
            || (!u.equals(
                u.path(this, &["_banner", "parent"])?,
                u.path(this, &["look", "_content"])?,
            ))
        {
            return Ok(Undefined);
        }
        let passed = Number(f64::from(u.int(Number(f64::from(u.int(Number(
            ((u.number(u.builtin(Builtin::Time, &[])?))
                - (u.number(u.path(this, &["win", "_roomAt"])?)))
                / (1000.0),
        )))))));
        let fit = Number(f64::from(u.int(u.send(this, "myFit", &[])?)));
        let unfit = u.coerce(
            if u.equals(fit, Number(1.0)) {
                u.send(
                    u.get(this, "win")?,
                    "say",
                    &[u.text("st_srp_rooms_unfit_kit")],
                )?
            } else {
                if u.equals(fit, Number(2.0)) {
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_unfit_gear")],
                    )?
                } else {
                    u.text("")
                }
            },
            Kind::String,
        );
        if u.equals(u.path(this, &["win", "_room", "phase"])?, Number(3.0)) {
            u.set(
                u.get(this, "_bannerLabel")?,
                "text",
                u.send(
                    u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_voting")])?,
                    "toUpperCase",
                    &[],
                )?,
            )?;
            u.set(
                u.get(this, "_banner")?,
                "text",
                u.send(
                    u.class("survarium.rooms.RoomsText")?,
                    "clock",
                    &[Number(
                        (u.number(u.path(this, &["win", "_room", "secs"])?)) - (u.number(passed)),
                    )],
                )?,
            )?;
            u.send(this, "hint", &[unfit, u.text("")])?;
        } else if u.equals(u.path(this, &["win", "_room", "phase"])?, Number(1.0)) {
            u.set(
                u.get(this, "_bannerLabel")?,
                "text",
                u.send(
                    u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_starts")])?,
                    "toUpperCase",
                    &[],
                )?,
            )?;
            u.set(
                u.get(this, "_banner")?,
                "text",
                u.send(
                    u.class("survarium.rooms.RoomsText")?,
                    "clock",
                    &[Number(
                        (u.number(u.path(this, &["win", "_room", "secs"])?)) - (u.number(passed)),
                    )],
                )?,
            )?;
            e = u.send(
                u.get(this, "win")?,
                "entry",
                &[u.path(this, &["win", "_room", "next"])?],
            )?;
            u.send(
                this,
                "hint",
                &[
                    unfit,
                    if !e.missing() {
                        u.add(&[
                            u.send(
                                u.get(this, "win")?,
                                "say",
                                &[u.text("st_srp_rooms_next_map")],
                            )?,
                            u.text(": "),
                            u.send(u.get(this, "win")?, "levelName", &[u.get(e, "level")?])?,
                            u.text(" · "),
                            u.send(u.get(this, "win")?, "weatherName", &[u.get(e, "weather")?])?,
                            u.text(" · "),
                            u.send(u.get(this, "win")?, "modeName", &[u.get(e, "mode")?])?,
                        ])
                    } else {
                        u.text("")
                    },
                ],
            )?;
        } else if u.equals(u.path(this, &["win", "_room", "phase"])?, Number(2.0)) {
            u.set(
                u.get(this, "_bannerLabel")?,
                "text",
                u.send(
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_playing")],
                    )?,
                    "toUpperCase",
                    &[],
                )?,
            )?;
            played = u.send(
                u.get(this, "win")?,
                "entry",
                &[u.path(this, &["win", "_room", "last"])?],
            )?;
            played_mode = Number(f64::from(u.int(
                if !u.equals(u.path(this, &["win", "_room", "lastMode"])?, Number(0.0)) {
                    u.path(this, &["win", "_room", "lastMode"])?
                } else {
                    if !played.missing() {
                        u.get(played, "mode")?
                    } else {
                        Number(0.0)
                    }
                },
            )));
            u.send(
                u.class("survarium.rooms.RoomsLook")?,
                "fitName",
                &[
                    u.get(this, "_bannerMap")?,
                    if !played.missing() {
                        u.add(&[
                            u.send(u.get(this, "win")?, "levelName", &[u.get(played, "level")?])?,
                            u.text(" · "),
                            u.send(u.get(this, "win")?, "modeName", &[played_mode])?,
                        ])
                    } else {
                        u.text("")
                    },
                    u.text(""),
                ],
            )?;
            u.set(
                u.get(this, "_banner")?,
                "text",
                u.send(
                    u.class("survarium.rooms.RoomsText")?,
                    "clock",
                    &[u.plus(u.path(this, &["win", "_room", "secs"])?, passed)],
                )?,
            )?;
            why = u.coerce(
                u.send(
                    u.class("survarium.rooms.RoomsText")?,
                    "joinWhyText",
                    &[u.path(this, &["win", "_room", "joinWhy"])?],
                )?,
                Kind::String,
            );
            u.set(
                u.get(this, "_bannerHint")?,
                "text",
                if u.compare(
                    u.path(this, &["win", "_room", "joinIn"])?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                ) {
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[
                            u.text("st_srp_rooms_join_in"),
                            u.send(
                                u.class("Math")?,
                                "max",
                                &[
                                    Number(0.0),
                                    Number(
                                        (u.number(u.path(this, &["win", "_room", "joinIn"])?))
                                            - (u.number(passed)),
                                    ),
                                ],
                            )?,
                        ],
                    )?
                } else {
                    if !u.equals(why, u.text("")) {
                        why
                    } else {
                        if !u.equals(unfit, u.text("")) {
                            unfit
                        } else {
                            u.send(
                                u.get(this, "win")?,
                                "say",
                                &[u.text("st_srp_rooms_late_hint")],
                            )?
                        }
                    }
                },
            )?;
        } else if u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "isPrivate",
            &[u.path(this, &["win", "_room", "kind"])?],
        )?) {
            u.set(
                u.get(this, "_bannerLabel")?,
                "text",
                u.send(
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_waiting_short")],
                    )?,
                    "toUpperCase",
                    &[],
                )?,
            )?;
            u.set(
                u.get(this, "_banner")?,
                "text",
                u.add(&[
                    u.path(this, &["win", "_room", "members", "length"])?,
                    u.text(" / "),
                    u.send(
                        u.class("survarium.rooms.RoomsLook")?,
                        "places",
                        &[u.path(this, &["win", "_room"])?],
                    )?,
                ]),
            )?;
            u.send(
                this,
                "hint",
                &[
                    unfit,
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[if u.truth(u.path(this, &["win", "_room", "owner"])?) {
                            u.text("st_srp_rooms_start_hint")
                        } else {
                            u.text("st_srp_rooms_waiting_owner")
                        }],
                    )?,
                ],
            )?;
        } else {
            u.set(
                u.get(this, "_bannerLabel")?,
                "text",
                u.send(
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[u.text("st_srp_rooms_waiting_short")],
                    )?,
                    "toUpperCase",
                    &[],
                )?,
            )?;
            u.set(
                u.get(this, "_banner")?,
                "text",
                u.add(&[
                    u.path(this, &["win", "_room", "members", "length"])?,
                    u.text(" / "),
                    if u.truth(u.path(this, &["win", "_room", "mixed"])?) {
                        u.send(
                            u.class("survarium.rooms.RoomsLook")?,
                            "places",
                            &[u.path(this, &["win", "_room"])?],
                        )?
                    } else {
                        u.path(this, &["win", "_room", "min"])?
                    },
                ]),
            )?;
            u.send(
                this,
                "hint",
                &[
                    u.text(""),
                    u.send(
                        u.get(this, "win")?,
                        "say",
                        &[if u.truth(u.path(this, &["win", "_room", "mixed"])?) {
                            u.text("st_srp_rooms_vote_bots")
                        } else {
                            u.text("st_srp_rooms_waiting")
                        }],
                    )?,
                ],
            )?;
            u.send(
                u.class("survarium.rooms.RoomsLook")?,
                "fitSize",
                &[u.get(this, "_bannerHint")?, Number(11.0)],
            )?;
            u.send(
                u.class("survarium.rooms.Letters")?,
                "onFoot",
                &[
                    u.get(this, "_bannerHint")?,
                    u.send(
                        u.class("survarium.rooms.Letters")?,
                        "footOf",
                        &[u.get(this, "_bannerLabel")?],
                    )?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn hint(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let unfit = u.coerce(Value::arg(args, 0), Kind::String);
        let usual = u.coerce(Value::arg(args, 1), Kind::String);

        let refused = u.coerce(
            if u.equals(unfit, u.text("")) {
                u.send(u.get(this, "win")?, "refusal", &[])?
            } else {
                u.text("")
            },
            Kind::String,
        );
        u.set(
            u.get(this, "_bannerHint")?,
            "text",
            if !u.equals(unfit, u.text("")) {
                unfit
            } else {
                if !u.equals(refused, u.text("")) {
                    refused
                } else {
                    usual
                }
            },
        )?;
        u.set(
            u.get(this, "_bannerHint")?,
            "textColor",
            if !u.equals(refused, u.text("")) {
                Number(16747130.0)
            } else {
                Number(9675695.0)
            },
        )?;
        Ok(Undefined)
    }

    fn on_leave(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.equals(u.path(this, &["win", "_view"])?, u.text("room")))
            && (!u.path(this, &["win", "_room"])?.missing())
        {
            u.send(
                u.get(this, "win")?,
                "ask",
                &[
                    u.get(u.class("survarium.rooms.RoomsWire")?, "LEAVE")?,
                    Number(1.0),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_join_match(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.compare(
            u.path(this, &["win", "_steps", "length"])?,
            Number(0.0),
            Comparison::Greater,
        ) {
            return Ok(Undefined);
        }
        u.send(u.get(this, "win")?, "busy", &[e])?;
        u.send(
            u.get(this, "win")?,
            "ask",
            &[
                u.get(u.class("survarium.rooms.RoomsWire")?, "JOIN_MATCH")?,
                Number(1.0),
            ],
        )?;
        u.set(
            u.get(this, "win")?,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(5000.0)),
        )?;
        Ok(Undefined)
    }

    fn on_start(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if (u.compare(
            u.path(this, &["win", "_steps", "length"])?,
            Number(0.0),
            Comparison::Greater,
        )) || (!(u.truth(u.send(this, "startsByOwner", &[])?)))
        {
            return Ok(Undefined);
        }
        u.send(u.get(this, "win")?, "busy", &[e])?;
        u.set(u.get(this, "win")?, "_code", Number(0.0))?;
        u.send(
            u.get(this, "win")?,
            "ask",
            &[
                u.get(u.class("survarium.rooms.RoomsWire")?, "START")?,
                Number(1.0),
            ],
        )?;
        u.set(
            u.get(this, "win")?,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(5000.0)),
        )?;
        Ok(Undefined)
    }

    fn on_switch(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let to = u.path(e, &["currentTarget", "data"])?;
        if (to.missing())
            || (u.compare(
                u.path(this, &["win", "_steps", "length"])?,
                Number(0.0),
                Comparison::Greater,
            ))
        {
            return Ok(Undefined);
        }
        u.send(u.get(this, "win")?, "busy", &[e])?;
        u.set(u.get(this, "win")?, "_code", Number(0.0))?;
        u.send(
            u.get(this, "win")?,
            "ask",
            &[
                u.plus(
                    u.get(u.class("survarium.rooms.RoomsWire")?, "JOIN")?,
                    u.get(to, "key")?,
                ),
                Number(1.0),
            ],
        )?;
        u.set(
            u.get(this, "win")?,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(5000.0)),
        )?;
        Ok(Undefined)
    }

    fn ballot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);

        let mut slot: Value;
        let mut cell: Value;
        let count = Number(f64::from(u.int(u.path(room, &["cards", "length"])?)));
        let grid = Flag(u.truth(if u.truth(u.get(room, "mixed")?) {
            Flag(u.compare(u.get(room, "botCards")?, Number(0.0), Comparison::Greater))
        } else {
            Flag(u.compare(
                count,
                u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_COLUMNS")?,
                Comparison::Greater,
            ))
        }));
        let title = u.coerce(
            u.send(
                u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_vote")])?,
                "toUpperCase",
                &[],
            )?,
            Kind::String,
        );
        if u.truth(grid) {
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    u.path(this, &["look", "_content"])?,
                    title,
                    Number((u.number(u.path(this, &["look", "_w"])?)) - (416.0)),
                    u.get(u.class("survarium.rooms.RoomsRoom")?, "INFO_LINE")?,
                    Number(400.0),
                    Number(15.0),
                    Number(15265522.0),
                    u.text("right"),
                ],
            )?;
        } else {
            u.send(
                u.get(this, "look")?,
                "text",
                &[
                    u.path(this, &["look", "_content"])?,
                    title,
                    Number(16.0),
                    Number(140.0),
                    Number(400.0),
                    Number(16.0),
                    Number(15265522.0),
                ],
            )?;
        }
        let top = Number(f64::from(u.int(if u.truth(grid) {
            Number(138.0)
        } else {
            Number(168.0)
        })));
        let width = Number(f64::from(u.int(Number(f64::from(u.int(Number(
            (((u.number(u.path(this, &["look", "_w"])?)) - (32.0))
                - (((u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_COLUMNS")?))
                    - (1.0))
                    * (u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_GAP")?))))
                / (u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_COLUMNS")?)),
        )))))));
        let mut area = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(190.0),
                Number(f64::from(u.int(Number(
                    ((u.number(u.path(this, &["look", "_h"])?)) - (168.0)) * (0.48),
                )))),
            ],
        )?)));
        if (u.truth(u.send(
            u.class("survarium.constants.RoomKind")?,
            "isPrivate",
            &[u.get(room, "kind")?],
        )?)) && (!u.get(room, "teams")?.missing())
        {
            area = Number(f64::from(u.int(Number(
                (u.number(area))
                    - (u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "TEAM_HEAD")?)),
            ))));
        }
        let bottom = Number(f64::from(u.int(u.plus(Number(168.0), area))));
        let height = Number(f64::from(u.int(if u.truth(grid) {
            Number(f64::from(u.int(Number(
                (((u.number(bottom)) - (u.number(top)))
                    - (u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_ROW_GAP")?)))
                    / (2.0),
            ))))
        } else {
            area
        })));
        let mut i = Number(0.0);
        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            slot = Number(f64::from(u.int(if !(u.truth(u.get(room, "mixed")?)) {
                i
            } else {
                if u.compare(i, u.get(room, "botCards")?, Comparison::Less) {
                    u.plus(
                        u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_COLUMNS")?,
                        i,
                    )
                } else {
                    Number((u.number(i)) - (u.number(u.get(room, "botCards")?)))
                }
            })));
            cell = u.send(
                this,
                "voteCard",
                &[
                    room,
                    u.at(u.get(room, "cards")?, i)?,
                    width,
                    height,
                    grid,
                    i,
                ],
            )?;
            u.set(
                cell,
                "x",
                u.plus(
                    Number(16.0),
                    Number(
                        ((u.number(slot))
                            % (u.number(
                                u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_COLUMNS")?,
                            )))
                            * (u.number(u.plus(
                                width,
                                u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_GAP")?,
                            ))),
                    ),
                ),
            )?;
            u.set(
                cell,
                "y",
                u.plus(
                    top,
                    Number(
                        (f64::from(u.int(Number(
                            (u.number(slot))
                                / (u.number(
                                    u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_COLUMNS")?,
                                )),
                        )))) * (u.number(u.plus(
                            height,
                            u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_ROW_GAP")?,
                        ))),
                    ),
                ),
            )?;
            u.set(cell, "name", u.string(i))?;
            u.send(
                u.path(this, &["look", "presses"])?,
                "add",
                &[cell, u.get(this, "onVote")?],
            )?;
            u.send(u.path(this, &["look", "_content"])?, "addChild", &[cell])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(u.plus(bottom, Number(16.0))))))
    }

    fn vote_card(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        let card = Value::arg(args, 1);
        let w = Number(f64::from(u.int(Value::arg(args, 2))));
        let h = Number(f64::from(u.int(Value::arg(args, 3))));
        let grid = Flag(u.truth(Value::arg(args, 4)));
        let index = Number(f64::from(u.int(Value::arg(args, 5))));

        let fade: Value;

        let full_line: Value;
        let left: Value;

        let emblem_left: Value;

        let bots: Value;

        let cell = u.construct(u.class("Sprite")?, &[])?;
        let entry = u.send(u.get(this, "win")?, "entry", &[u.get(card, "map")?])?;
        if !entry.missing() {
            u.send(
                cell,
                "addChild",
                &[u.send(
                    u.get(this, "look")?,
                    "mapRender",
                    &[
                        u.get(entry, "level")?,
                        u.get(entry, "weather")?,
                        w,
                        h,
                        Number(2.0),
                        u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_PICTURE_TOP")?,
                    ],
                )?],
            )?;
        }
        let chosen = Flag(u.truth({
            let test = Flag(u.equals(u.get(room, "phase")?, Number(1.0)));
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(card, "map")?, u.get(room, "next")?))
            }
        }));
        if (u.equals(u.get(room, "phase")?, Number(1.0))) && (!(u.truth(chosen))) {
            u.set(cell, "alpha", Number(0.45))?;
        }
        let shade = u.construct(u.class("Shape")?, &[])?;
        u.send(cell, "addChild", &[shade])?;
        if u.truth(grid) {
            fade = u.construct(u.class("Matrix")?, &[])?;
            u.send(
                fade,
                "createGradientBox",
                &[
                    w,
                    h,
                    Number((u.number(u.get(u.class("Math")?, "PI")?)) / (2.0)),
                ],
            )?;
            u.send(
                u.get(shade, "graphics")?,
                "beginGradientFill",
                &[
                    u.get(u.class("GradientType")?, "LINEAR")?,
                    u.list(&[
                        Number(264461.0),
                        Number(264461.0),
                        Number(264461.0),
                        Number(264461.0),
                    ]),
                    u.list(&[Number(0.68), Number(0.04), Number(0.78), Number(0.97)]),
                    u.list(&[Number(0.0), Number(88.0), Number(186.0), Number(255.0)]),
                    fade,
                ],
            )?;
            u.send(
                u.get(shade, "graphics")?,
                "drawRect",
                &[Number(0.0), Number(0.0), w, h],
            )?;
            u.send(u.get(shade, "graphics")?, "endFill", &[])?;
        } else {
            u.send(
                u.get(shade, "graphics")?,
                "beginFill",
                &[Number(0.0), Number(0.62)],
            )?;
            u.send(
                u.get(shade, "graphics")?,
                "drawRect",
                &[Number(0.0), Number((u.number(h)) - (58.0)), w, Number(58.0)],
            )?;
            u.send(u.get(shade, "graphics")?, "endFill", &[])?;
        }
        let share = Number(u.number(
            if u.compare(
                u.path(room, &["members", "length"])?,
                Number(0.0),
                Comparison::Greater,
            ) {
                Number(
                    (u.number(u.get(card, "votes")?))
                        / (u.number(u.path(room, &["members", "length"])?)),
                )
            } else {
                Number(0.0)
            },
        ));
        let bar_y = Number(f64::from(u.int(Number(
            (u.number(h))
                - (u.number(if u.truth(grid) {
                    Number(8.0)
                } else {
                    Number(10.0)
                })),
        ))));
        let bar_h = Number(f64::from(u.int(if u.truth(grid) {
            Number(3.0)
        } else {
            Number(5.0)
        })));
        u.send(
            u.get(shade, "graphics")?,
            "beginFill",
            &[Number(16777215.0), Number(0.14)],
        )?;
        u.send(
            u.get(shade, "graphics")?,
            "drawRect",
            &[Number(12.0), bar_y, Number((u.number(w)) - (24.0)), bar_h],
        )?;
        u.send(u.get(shade, "graphics")?, "endFill", &[])?;
        u.send(
            u.get(shade, "graphics")?,
            "beginFill",
            &[Number(14722638.0)],
        )?;
        u.send(
            u.get(shade, "graphics")?,
            "drawRect",
            &[
                Number(12.0),
                bar_y,
                Number(((u.number(w)) - (24.0)) * (u.number(share))),
                bar_h,
            ],
        )?;
        u.send(u.get(shade, "graphics")?, "endFill", &[])?;
        u.send(
            u.get(shade, "graphics")?,
            "lineStyle",
            &[
                if (u.truth(u.get(card, "mine")?)) || (u.truth(chosen)) {
                    Number(3.0)
                } else {
                    Number(1.0)
                },
                if u.truth(chosen) {
                    Number(16777215.0)
                } else {
                    if u.truth(u.get(card, "mine")?) {
                        Number(14722638.0)
                    } else {
                        Number(2503228.0)
                    }
                },
            ],
        )?;
        u.send(
            u.get(shade, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        let tag_top = Number(f64::from(u.int(if u.truth(grid) {
            Number(7.0)
        } else {
            Number(10.0)
        })));
        let mut votes = Null;
        let mut name_width = Number(f64::from(u.int(Number((u.number(w)) - (24.0)))));
        let mut mode_width = Number(f64::from(u.int(Number((u.number(w)) - (44.0)))));
        let mode = Number(f64::from(u.int(
            if (!u.equals(u.get(card, "mode")?, Number(0.0))) || (!(u.truth(entry))) {
                u.get(card, "mode")?
            } else {
                u.get(entry, "mode")?
            },
        )));
        if u.truth(grid) {
            full_line = Flag(u.equals(mode, Number(21.0)));
            left = Number(f64::from(u.int(u.send(
                this,
                "voteBadge",
                &[
                    cell,
                    card,
                    w,
                    if u.truth(full_line) {
                        Number(
                            (u.number(
                                u.get(u.class("survarium.rooms.RoomsRoom")?, "GRID_NEXT_LINE")?,
                            )) - ((u
                                .number(u.get(u.class("survarium.rooms.RoomsRoom")?, "TAG_H")?))
                                / (2.0)),
                        )
                    } else {
                        tag_top
                    },
                ],
            )?)));
            mode_width = Number(f64::from(u.int(if u.truth(full_line) {
                Number((u.number(w)) - (32.0))
            } else {
                Number((u.number(left)) - (26.0))
            })));
        } else {
            votes = u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    cell,
                    u.string(u.get(card, "votes")?),
                    Number((u.number(w)) - (70.0)),
                    Number(
                        (u.number(h))
                            - (u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "MAP_LINE")?)),
                    ),
                    Number(58.0),
                    Number(24.0),
                    Number(14722638.0),
                    u.text("right"),
                ],
            )?;
            name_width = Number(f64::from(u.int(Number(
                ((u.number(w)) - (u.number(u.get(votes, "textWidth")?))) - (34.0),
            ))));
        }
        let mut next_width = Number(f64::from(u.int(Number((u.number(w)) - (24.0)))));
        if !u.get(card, "factions")?.missing() {
            emblem_left = Number(f64::from(u.int(u.send(
                u.class("survarium.rooms.RoomsRoom")?,
                "voteEmblems",
                &[cell, u.get(card, "factions")?, w, h, grid],
            )?)));
            if u.truth(grid) {
                next_width = Number(f64::from(u.int(Number((u.number(emblem_left)) - (16.0)))));
            }
        }
        if u.truth(chosen) {
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    cell,
                    u.send(
                        u.send(
                            u.get(this, "win")?,
                            "say",
                            &[u.text("st_srp_rooms_next_map")],
                        )?,
                        "toUpperCase",
                        &[],
                    )?,
                    Number(12.0),
                    if u.truth(grid) {
                        u.get(u.class("survarium.rooms.RoomsRoom")?, "GRID_NEXT_LINE")?
                    } else {
                        u.get(u.class("survarium.rooms.RoomsRoom")?, "NEXT_LINE")?
                    },
                    next_width,
                    Number(13.0),
                    Number(16777215.0),
                    u.text("left"),
                    u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_MODE_SMALLEST")?,
                ],
            )?;
        }
        let weather_line = Number(
            (u.number(h))
                - (u.number(if u.truth(grid) {
                    u.get(u.class("survarium.rooms.RoomsRoom")?, "GRID_WEATHER_LINE")?
                } else {
                    u.get(u.class("survarium.rooms.RoomsRoom")?, "WEATHER_LINE")?
                })),
        );
        let weather_size = Number(f64::from(u.int(if u.truth(grid) {
            Number(12.0)
        } else {
            Number(13.0)
        })));
        if u.truth(u.get(room, "mixed")?) {
            bots = Flag(u.compare(index, u.get(room, "botCards")?, Comparison::Less));
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    cell,
                    if u.truth(bots) {
                        u.send(
                            u.send(u.get(this, "win")?, "say", &[u.text("st_srp_rooms_bots")])?,
                            "toUpperCase",
                            &[],
                        )?
                    } else {
                        u.text("PvP")
                    },
                    Number((u.number(w)) - (106.0)),
                    weather_line,
                    Number(94.0),
                    weather_size,
                    if u.truth(bots) {
                        Number(14722638.0)
                    } else {
                        Number(13490400.0)
                    },
                    u.text("right"),
                    u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_MODE_SMALLEST")?,
                ],
            )?;
        }
        if entry.missing() {
            return Ok(cell);
        }
        let title = u.coerce(
            u.send(u.get(this, "win")?, "modeName", &[mode])?,
            Kind::String,
        );
        let label = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                cell,
                u.send(title, "toUpperCase", &[])?,
                Number(16.0),
                u.plus(
                    tag_top,
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "TAG_H")?)) / (2.0),
                    ),
                ),
                mode_width,
                Number(13.0),
                Number(16777215.0),
                u.text("left"),
                u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_MODE_SMALLEST")?,
            ],
        )?;
        let tag = u.construct(u.class("Shape")?, &[])?;
        if u.truth(grid) {
            u.send(
                u.get(tag, "graphics")?,
                "beginFill",
                &[Number(330254.0), Number(0.8)],
            )?;
            u.send(
                u.get(tag, "graphics")?,
                "drawRect",
                &[
                    Number(8.0),
                    tag_top,
                    u.plus(u.get(label, "textWidth")?, Number(18.0)),
                    u.get(u.class("survarium.rooms.RoomsRoom")?, "TAG_H")?,
                ],
            )?;
            u.send(u.get(tag, "graphics")?, "endFill", &[])?;
            u.send(
                u.get(tag, "graphics")?,
                "beginFill",
                &[u.send(u.class("survarium.rooms.RoomsLook")?, "modeColour", &[mode])?],
            )?;
            u.send(
                u.get(tag, "graphics")?,
                "drawRect",
                &[
                    Number(8.0),
                    tag_top,
                    Number(3.0),
                    u.get(u.class("survarium.rooms.RoomsRoom")?, "TAG_H")?,
                ],
            )?;
        } else {
            u.send(
                u.get(tag, "graphics")?,
                "lineStyle",
                &[
                    Number(1.0),
                    u.send(u.class("survarium.rooms.RoomsLook")?, "modeColour", &[mode])?,
                ],
            )?;
            u.send(
                u.get(tag, "graphics")?,
                "beginFill",
                &[Number(0.0), Number(0.7)],
            )?;
            u.send(
                u.get(tag, "graphics")?,
                "drawRect",
                &[
                    Number(10.0),
                    tag_top,
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            Number((u.number(w)) - (20.0)),
                            u.plus(u.get(label, "textWidth")?, Number(16.0)),
                        ],
                    )?,
                    u.get(u.class("survarium.rooms.RoomsRoom")?, "TAG_H")?,
                ],
            )?;
        }
        u.send(u.get(tag, "graphics")?, "endFill", &[])?;
        u.send(
            cell,
            "addChildAt",
            &[tag, u.send(cell, "getChildIndex", &[label])?],
        )?;
        let map_name = u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                cell,
                u.send(u.get(this, "win")?, "levelName", &[u.get(entry, "level")?])?,
                Number(12.0),
                Number(
                    (u.number(h))
                        - (u.number(if u.truth(grid) {
                            u.get(u.class("survarium.rooms.RoomsRoom")?, "GRID_MAP_LINE")?
                        } else {
                            u.get(u.class("survarium.rooms.RoomsRoom")?, "MAP_LINE")?
                        })),
                ),
                name_width,
                if u.truth(grid) {
                    Number(19.0)
                } else {
                    Number(21.0)
                },
                Number(16777215.0),
                u.text("left"),
                u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_NAME_SMALLEST")?,
            ],
        )?;
        if !votes.missing() {
            u.send(
                u.class("survarium.rooms.Letters")?,
                "onFoot",
                &[
                    votes,
                    u.send(u.class("survarium.rooms.Letters")?, "footOf", &[map_name])?,
                ],
            )?;
        }
        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                cell,
                u.send(
                    u.send(
                        u.get(this, "win")?,
                        "weatherName",
                        &[u.get(entry, "weather")?],
                    )?,
                    "toUpperCase",
                    &[],
                )?,
                Number(12.0),
                weather_line,
                Number(
                    (u.number(w))
                        - (u.number(if u.truth(u.get(room, "mixed")?) {
                            Number(122.0)
                        } else {
                            Number(80.0)
                        })),
                ),
                weather_size,
                Number(13490400.0),
                u.text("left"),
                u.get(u.class("survarium.rooms.RoomsRoom")?, "CARD_MODE_SMALLEST")?,
            ],
        )?;
        Ok(cell)
    }

    fn vote_emblems(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let cell = Value::arg(args, 0);
        let factions = Value::arg(args, 1);
        let w = Number(f64::from(u.int(Value::arg(args, 2))));
        let h = Number(f64::from(u.int(Value::arg(args, 3))));
        let grid = Flag(u.truth(Value::arg(args, 4)));

        let mut icon: Value;
        let size = Number(f64::from(u.int(if u.truth(grid) {
            u.get(this, "GRID_EMBLEM_H")?
        } else {
            Number(38.0)
        })));
        let left = Number(f64::from(u.int(Number(
            ((f64::from(u.int(Number((u.number(w)) / (2.0))))) - (u.number(size))) - (3.0),
        ))));
        let mut team = Number(0.0);
        while u.compare(team, Number(2.0), Comparison::Less) {
            u.iteration()?;
            icon = u.construct(u.class("top_fla.topFactionIcons_80")?, &[])?;
            u.send(
                icon,
                "gotoAndStop",
                &[u.plus(u.at(factions, team)?, Number(1.0))],
            )?;
            u.set(
                icon,
                "scaleX",
                u.set(
                    icon,
                    "scaleY",
                    Number(
                        (u.number(size))
                            / (u.number(u.send(
                                u.class("Math")?,
                                "max",
                                &[u.get(icon, "width")?, u.get(icon, "height")?],
                            )?)),
                    ),
                )?,
            )?;
            u.set(
                icon,
                "x",
                u.plus(
                    left,
                    Number((u.number(team)) * (u.number(u.plus(size, Number(6.0))))),
                ),
            )?;
            u.set(
                icon,
                "y",
                if u.truth(grid) {
                    Number(
                        (u.number(u.get(this, "GRID_NEXT_LINE")?))
                            - ((u.number(u.get(this, "GRID_EMBLEM_H")?)) / (2.0)),
                    )
                } else {
                    Number(
                        (f64::from(u.int(Number(((u.number(h)) - (u.number(size))) / (2.0)))))
                            - (10.0),
                    )
                },
            )?;
            u.set(
                icon,
                "filters",
                u.list(&[u.construct(
                    u.class("GlowFilter")?,
                    &[
                        Number(0.0),
                        Number(0.9),
                        Number(3.0),
                        Number(3.0),
                        Number(2.0),
                    ],
                )?]),
            )?;
            u.send(cell, "addChild", &[icon])?;
            team = Number(f64::from(u.int(Number((u.number(team)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(left))))
    }

    fn vote_badge(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let cell = Value::arg(args, 0);
        let card = Value::arg(args, 1);
        let w = Number(f64::from(u.int(Value::arg(args, 2))));
        let top = Number(f64::from(u.int(Value::arg(args, 3))));

        let number_width = Number(f64::from(u.int(Number(29.0))));
        let badge = Number(f64::from(u.int(u.plus(
            number_width,
            if u.truth(u.get(card, "mine")?) {
                Number(20.0)
            } else {
                Number(0.0)
            },
        ))));
        let left = Number(f64::from(
            u.int(Number(((u.number(w)) - (u.number(badge))) - (7.0))),
        ));
        let plate = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(plate, "graphics")?,
            "beginFill",
            &[
                if u.truth(u.get(card, "mine")?) {
                    Number(14722638.0)
                } else {
                    Number(330254.0)
                },
                if u.truth(u.get(card, "mine")?) {
                    Number(1.0)
                } else {
                    Number(0.84)
                },
            ],
        )?;
        u.send(
            u.get(plate, "graphics")?,
            "drawRect",
            &[
                left,
                top,
                badge,
                u.get(u.class("survarium.rooms.RoomsRoom")?, "TAG_H")?,
            ],
        )?;
        u.send(u.get(plate, "graphics")?, "endFill", &[])?;
        if u.truth(u.get(card, "mine")?) {
            u.send(
                u.get(plate, "graphics")?,
                "lineStyle",
                &[Number(2.5), Number(1053720.0)],
            )?;
            u.send(
                u.get(plate, "graphics")?,
                "moveTo",
                &[u.plus(left, Number(7.0)), u.plus(top, Number(12.0))],
            )?;
            u.send(
                u.get(plate, "graphics")?,
                "lineTo",
                &[u.plus(left, Number(11.0)), u.plus(top, Number(16.0))],
            )?;
            u.send(
                u.get(plate, "graphics")?,
                "lineTo",
                &[u.plus(left, Number(18.0)), u.plus(top, Number(8.0))],
            )?;
        }
        u.send(cell, "addChild", &[plate])?;
        u.send(
            u.get(this, "look")?,
            "rowText",
            &[
                cell,
                u.string(u.get(card, "votes")?),
                Number(((u.number(w)) - (7.0)) - (u.number(number_width))),
                u.plus(
                    top,
                    Number(
                        (u.number(u.get(u.class("survarium.rooms.RoomsRoom")?, "TAG_H")?)) / (2.0),
                    ),
                ),
                number_width,
                Number(17.0),
                if u.truth(u.get(card, "mine")?) {
                    Number(1053720.0)
                } else {
                    Number(15265522.0)
                },
                u.text("center"),
            ],
        )?;
        Ok(Number(f64::from(u.int(left))))
    }

    fn on_vote(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let card = Value::arg(args, 0);
        u.send(u.class("survarium.rooms.RoomsLook")?, "clickSound", &[])?;
        u.send(
            u.get(this, "win")?,
            "ask",
            &[
                u.plus(
                    u.get(u.class("survarium.rooms.RoomsWire")?, "VOTE")?,
                    Number(f64::from(u.int(u.get(card, "name")?))),
                ),
                Number(1.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_kick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if !u.path(this, &["win", "_room"])?.missing() {
            u.send(
                u.get(this, "win")?,
                "ask",
                &[
                    u.add(&[
                        u.get(u.class("survarium.rooms.RoomsWire")?, "KICK")?,
                        Number(f64::from(u.int(u.path(e, &["currentTarget", "data"])?))),
                        Number(
                            (20.0)
                                * ((f64::from(u.int(u.path(this, &["win", "_room", "serial"])?)))
                                    % (495.0)),
                        ),
                    ]),
                    Number(1.0),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn whole_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0))));
        let cut = u.coerce(Value::arg(args, 1), Kind::String);

        if (((u.path(this, &["win", "_room"])?.missing())
            || (u.path(this, &["win", "_seen"])?.missing()))
            || (!u.equals(
                u.path(this, &["win", "_seen", "key"])?,
                u.path(this, &["win", "_room", "key"])?,
            )))
            || (u.compare(
                place,
                u.path(this, &["win", "_seen", "members", "length"])?,
                Comparison::GreaterEqual,
            ))
        {
            return Ok(u.coerce(cut, Kind::String));
        }
        let whole = u.coerce(
            u.string(u.get(
                u.at(u.path(this, &["win", "_seen", "members"])?, place)?,
                "name",
            )?),
            Kind::String,
        );
        let head = u.coerce(
            if u.equals(
                u.send(
                    cut,
                    "charAt",
                    &[Number((u.number(u.get(cut, "length")?)) - (1.0))],
                )?,
                u.text("…"),
            ) {
                u.send(
                    cut,
                    "substr",
                    &[
                        Number(0.0),
                        Number((u.number(u.get(cut, "length")?)) - (1.0)),
                    ],
                )?
            } else {
                cut
            },
            Kind::String,
        );
        Ok(u.coerce(
            if u.equals(
                u.send(whole, "substr", &[Number(0.0), u.get(head, "length")?])?,
                head,
            ) {
                whole
            } else {
                cut
            },
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ALERT_SECS", Number(10.0))?;
        u.set(this, "TEAM_HEAD", Number(20.0))?;
        u.set(this, "CHIP_W", Number(22.0))?;
        u.set(this, "CARD_GAP", Number(14.0))?;
        u.set(this, "CARD_NAME_SMALLEST", Number(12.0))?;
        u.set(this, "CARD_MODE_SMALLEST", Number(10.0))?;
        u.set(this, "CARD_COLUMNS", Number(4.0))?;
        u.set(this, "CARD_ROW_GAP", Number(10.0))?;
        u.set(this, "CARD_PICTURE_TOP", Number(0.4))?;
        u.set(this, "TAG_H", Number(24.0))?;
        u.set(this, "MAP_LINE", Number(39.0))?;
        u.set(this, "WEATHER_LINE", Number(20.0))?;
        u.set(this, "NEXT_LINE", Number(50.0))?;
        u.set(this, "GRID_MAP_LINE", Number(35.0))?;
        u.set(this, "GRID_WEATHER_LINE", Number(18.0))?;
        u.set(this, "GRID_NEXT_LINE", Number(44.0))?;
        u.set(this, "GRID_EMBLEM_H", Number(22.0))?;
        u.set(this, "INFO_LINE", Number(62.0))?;
        u.set(this, "BANNER_Y", Number(76.0))?;
        u.set(this, "BANNER_H", Number(50.0))?;
        u.set(this, "HINT_LINE", Number(-9.0))?;
        u.set(this, "PLAYED_LINE", Number(10.0))?;
        u.set(this, "PLAYERS_H", Number(38.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let win = Value::arg(args, 0);
        u.set(this, "_roomHits", u.list(&[]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "win", win)?;
        u.set(this, "look", u.get(win, "look")?)?;
        Ok(Undefined)
    }
}

pub mod rooms_text {
    use super::*;
    pub const ROOMS_TEXT: Panel = Panel {
        name: "survarium.rooms.RoomsText",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("WEATHER", Kind::Reference),
            Field("CODES", Kind::Reference),
            Field("JOIN_WHY", Kind::Reference),
            Method("levelKey", level_key),
            Method("levelName", level_name),
            Method("weatherName", weather_name),
            Method("modeName", mode_name),
            Method("teamSize", team_size),
            Field("TEAMS", Kind::String),
            Field("OWN", Kind::String),
            Method("sides", sides),
            Method("modeRow", mode_row),
            Method("codeText", code_text),
            Method("joinWhyText", join_why_text),
            Method("clock", clock),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn level_key(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let level = Number(f64::from(u.int(Value::arg(args, 0))));

        let row = u.send(
            u.class("survarium.rooms.MapPictures")?,
            "map",
            &[level, Number(0.0)],
        )?;
        Ok(u.coerce(
            if !row.missing() {
                u.get(row, "name")?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn level_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let level = Number(f64::from(u.int(Value::arg(args, 0))));

        let key = u.coerce(u.send(this, "levelKey", &[level])?, Kind::String);
        Ok(u.coerce(
            if !key.missing() {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[key],
                )?
            } else {
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_rooms_level")],
                    )?,
                    u.text(" "),
                    level,
                ])
            },
            Kind::String,
        ))
    }

    fn weather_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weather = Number(f64::from(u.int(Value::arg(args, 0))));

        let key = u.coerce(
            u.cast(
                u.at(u.get(this, "WEATHER")?, u.string(weather))?,
                u.class("String")?,
            ),
            Kind::String,
        );
        Ok(u.coerce(
            if !key.missing() {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[key],
                )?
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn mode_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0))));

        let row = u.send(this, "modeRow", &[mode])?;
        Ok(u.coerce(
            if !row.missing() {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.get(row, "name")?],
                )?
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn team_size(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let size = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "format",
                &[u.text("st_srp_pvb_team_size"), size, size],
            )?,
            Kind::String,
        ))
    }

    fn sides(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0))));

        let row = u.send(this, "modeRow", &[mode])?;
        Ok(u.coerce(
            if (!row.missing()) && (u.equals(u.get(row, "sides")?, u.get(this, "OWN")?)) {
                u.get(this, "OWN")?
            } else {
                u.get(this, "TEAMS")?
            },
            Kind::String,
        ))
    }

    fn mode_row(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut row: Value;
        {
            let iteration_values = u.get(u.class("survarium.rooms.Modes")?, "MODES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if u.equals(u.get(row, "mode")?, mode) {
                    return Ok(row);
                }
            }
        }
        Ok(Null)
    }

    fn code_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let code = Number(f64::from(u.int(Value::arg(args, 0))));
        let a = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))),
        ));
        let b = Number(f64::from(
            u.int(args.get(2).copied().unwrap_or(Number(0.0))),
        ));

        let key = u.coerce(
            u.cast(
                u.at(u.get(this, "CODES")?, u.string(code))?,
                u.class("String")?,
            ),
            Kind::String,
        );
        if key.missing() {
            return Ok(u.text(""));
        }
        Ok(u.coerce(
            if u.equals(code, Number(20.0)) {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[key, u.send(this, "clock", &[a])?],
                )?
            } else {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[key, a, b],
                )?
            },
            Kind::String,
        ))
    }

    fn join_why_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let why = Number(f64::from(u.int(Value::arg(args, 0))));

        let key = u.coerce(
            u.cast(
                u.at(u.get(this, "JOIN_WHY")?, u.string(why))?,
                u.class("String")?,
            ),
            Kind::String,
        );
        Ok(u.coerce(
            if !key.missing() {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[key],
                )?
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn clock(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut secs = Number(f64::from(u.int(Value::arg(args, 0))));

        if u.compare(secs, Number(0.0), Comparison::Less) {
            secs = Number(0.0);
        }
        let s = Number(f64::from(u.int(Number((u.number(secs)) % (60.0)))));
        Ok(u.coerce(
            u.add(&[
                Number(f64::from(u.int(Number((u.number(secs)) / (60.0))))),
                u.text(":"),
                if u.compare(s, Number(10.0), Comparison::Less) {
                    u.text("0")
                } else {
                    u.text("")
                },
                s,
            ]),
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "WEATHER",
            u.record(&[
                ("1", u.text("st_srp_weather_day")),
                ("2", u.text("st_srp_weather_rain")),
                ("3", u.text("st_srp_weather_evening")),
                ("4", u.text("st_srp_weather_night")),
                ("5", u.text("st_srp_weather_before_rain")),
            ]),
        )?;
        u.set(
            this,
            "CODES",
            u.record(&[
                ("2", u.text("st_srp_rooms_code_2")),
                ("3", u.text("st_srp_rooms_code_3")),
                ("4", u.text("st_srp_rooms_code_4")),
                ("5", u.text("st_srp_rooms_code_5")),
                ("6", u.text("st_srp_rooms_code_6")),
                ("7", u.text("st_srp_rooms_code_7")),
                ("8", u.text("st_srp_rooms_code_8")),
                ("9", u.text("st_srp_rooms_code_9")),
                ("10", u.text("st_srp_rooms_code_10")),
                ("11", u.text("st_srp_rooms_code_11")),
                ("12", u.text("st_srp_rooms_code_12")),
                ("13", u.text("st_srp_rooms_code_13")),
                ("14", u.text("st_srp_rooms_code_14")),
                ("16", u.text("st_srp_rooms_code_16")),
                ("17", u.text("st_srp_rooms_code_17")),
                ("18", u.text("st_srp_pvb_at_limit_count")),
                ("19", u.text("st_srp_rooms_code_19")),
                ("20", u.text("st_srp_rooms_code_20")),
                ("21", u.text("st_srp_rooms_code_21")),
                ("22", u.text("st_srp_rooms_code_22")),
            ]),
        )?;
        u.set(
            this,
            "JOIN_WHY",
            u.record(&[
                ("1", u.text("st_srp_rooms_join_why_1")),
                ("2", u.text("st_srp_rooms_join_why_2")),
                ("3", u.text("st_srp_rooms_join_why_3")),
                ("4", u.text("st_srp_rooms_join_why_4")),
                ("5", u.text("st_srp_rooms_join_why_5")),
                ("6", u.text("st_srp_rooms_join_why_6")),
                ("7", u.text("st_srp_rooms_join_why_7")),
                ("8", u.text("st_srp_rooms_join_why_8")),
                ("9", u.text("st_srp_rooms_join_why_9")),
            ]),
        )?;
        u.set(this, "TEAMS", u.text("teams"))?;
        u.set(this, "OWN", u.text("own"))?;
        Ok(Undefined)
    }
}

pub mod rooms_window {
    use super::*;
    pub const ROOMS_WINDOW: Panel = Panel {
        name: "survarium.rooms.RoomsWindow",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("me", Kind::Reference),
            Field("topMenu", Kind::Reference),
            Field("DESIGN_W", Kind::Number),
            Field("DESIGN_H", Kind::Number),
            Field("MIN_H", Kind::Int),
            Field("LEFT", Kind::Number),
            Field("RIGHT", Kind::Number),
            Field("TOP", Kind::Number),
            Field("BOTTOM_GAP", Kind::Number),
            Field("WINDOWS", Kind::Reference),
            Field("CODE_MS", Kind::Int),
            Field("PLAY_OPEN_MS", Kind::Int),
            Method("take", take),
        ],
        instance: &[
            Field("look", Kind::Reference),
            Field("listView", Kind::Reference),
            Field("createView", Kind::Reference),
            Field("roomView", Kind::Reference),
            Field("_panel", Kind::Reference),
            Field("_lobby", Kind::Reference),
            Field("_gear", Kind::Int),
            Field("_shown", Kind::Boolean),
            Field("_view", Kind::String),
            Field("_timer", Kind::Reference),
            Field("_now", Kind::Int),
            Field("_askedAt", Kind::Int),
            Field("_stateAskedAt", Kind::Int),
            Field("_stateKnown", Kind::Boolean),
            Field("_listAt", Kind::Int),
            Field("_fastUntil", Kind::Int),
            Field("_rooms", Kind::Reference),
            Field("_total", Kind::Int),
            Field("_room", Kind::Reference),
            Field("_roomAt", Kind::Int),
            Field("_code", Kind::Int),
            Field("_codeNumbers", Kind::Reference),
            Field("_codeAt", Kind::Int),
            Field("_pool", Kind::Reference),
            Field("_onlyShown", Kind::Reference),
            Field("_poolTotal", Kind::Int),
            Field("_poolPages", Kind::Reference),
            Field("_botSizes", Kind::Reference),
            Field("_botSize", Kind::Int),
            Field("_ffaPlayers", Kind::Int),
            Field("_form", Kind::Reference),
            Field("_formWanted", Kind::Boolean),
            Field("_formAskedAt", Kind::Int),
            Field("_account", Kind::String),
            Field("_steps", Kind::Reference),
            Field("_nativePlay", Kind::Boolean),
            Field("_tabText", Kind::String),
            Field("_poolAskedAt", Kind::Int),
            Field("_roomSig", Kind::String),
            Field("_queueKey", Kind::Int),
            Field("_queuePlace", Kind::Int),
            Field("_playAskedAt", Kind::Int),
            Field("_openedByPlayAt", Kind::Int),
            Field("_listSig", Kind::String),
            Field("_windowsSeen", Kind::Reference),
            Field("_stepsAt", Kind::Int),
            Field("_busyAt", Kind::Int),
            Field("_redraw", Kind::Boolean),
            Field("_answeredAt", Kind::Int),
            Field("_keys", Kind::Boolean),
            Field("_seen", Kind::Reference),
            Field("_membersKey", Kind::Int),
            Field("_membersAt", Kind::Int),
            Field("_chatKey", Kind::Int),
            Field("_friendRooms", Kind::Reference),
            Field("_offerAsk", Kind::Reference),
            Field("_offer", Kind::Reference),
            Read("shown", get_shown),
            Read("inRoom", get_in_room),
            Read("matchTakesDropCard", get_match_takes_drop_card),
            Method("setGear", set_gear),
            Method("signedIn", signed_in),
            Method("retitle", retitle),
            Method("tabChosen", tab_chosen),
            Method("playEnabled", play_enabled),
            Method("playLit", play_lit),
            Method("kitsChanged", kits_changed),
            Method("leaveRoom", leave_room),
            Method("leaveQueue", leave_queue),
            Method("played", played),
            Method("hidesSearch", hides_search),
            Field("_offerModal", Kind::Reference),
            Method("enterModals", enter_modals),
            Method("enterOfferModal", enter_offer_modal),
            Method("setTab", set_tab),
            Method("onFrame", on_frame),
            Method("resultsClosed", results_closed),
            Method("matchOver", match_over),
            Method("syncChatTab", sync_chat_tab),
            Method("askFriendRooms", ask_friend_rooms),
            Method("takeFriendRooms", take_friend_rooms),
            Method("joinFriend", join_friend),
            Method("askList", ask_list),
            Method("dropChatTab", drop_chat_tab),
            Method("overPanels", over_panels),
            Method("applyPlay", apply_play),
            Method("say", say),
            Method("levelName", level_name),
            Method("weatherName", weather_name),
            Method("modeName", mode_name),
            Method("botsOff", bots_off),
            Method("newRoomWithBots", new_room_with_bots),
            Method("quickPlay", quick_play),
            Method("resultsUp", results_up),
            Method("show", show),
            Method("toTop", to_top),
            Method("watchWindows", watch_windows),
            Method("layout", layout),
            Method("leavesRoom", leaves_room),
            Method("leavesQueue", leaves_queue),
            Method("marked", marked),
            Method("ask", ask),
            Method("onTimer", on_timer),
            Method("askPool", ask_pool),
            Method("poolIn", pool_in),
            Method("wantForm", want_form),
            Method("askForm", ask_form),
            Method("next", next),
            Method("settle", settle),
            Method("takePool", take_pool),
            Method("answer", answer),
            Method("answerRows", answer_rows),
            Method("levelText", level_text),
            Method("phaseText", phase_text),
            Method("entry", entry),
            Method("askMembers", ask_members),
            Method("takeMembers", take_members),
            Method("releaseInputFocus", release_input_focus),
            Method("clear", clear),
            Method("render", render),
            Method("drawTabs", draw_tabs),
            Method("onTab", on_tab),
            Method("askOffer", ask_offer),
            Method("takeOffer", take_offer),
            Method("goOn", go_on),
            Method("drawOffer", draw_offer),
            Method("onOfferAsIs", on_offer_as_is),
            Method("onOfferSwitch", on_offer_switch),
            Method("onOfferExit", on_offer_exit),
            Method("botSizes", bot_sizes),
            Method("botSize", bot_size),
            Method("codeTold", code_told),
            Method("refusal", refusal),
            Method("tabLabel", tab_label),
            Method("onHide", on_hide),
            Method("busy", busy),
            Method("pinRefused", pin_refused),
            Method("onContentClick", on_content_click),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);
        if !(u.truth(u.send(u.class("survarium.rooms.RoomsWire")?, "owns", &[rows])?)) {
            return Ok(Flag(false));
        }
        if !u.get(this, "me")?.missing() {
            match (|| -> Reply<Option<Value>> {
                u.send(u.get(this, "me")?, "answer", &[rows])?;
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }
        }
        Ok(Flag(true))
    }

    fn get_shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_shown")?)))
    }

    fn get_in_room(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!u.get(this, "_room")?.missing()))
    }

    fn get_match_takes_drop_card(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.get(this, "_room")?.missing());
            if u.truth(test) {
                test
            } else {
                u.send(
                    u.class("survarium.constants.RoomKind")?,
                    "takesDropCard",
                    &[u.path(this, &["_room", "kind"])?],
                )?
            }
        })))
    }

    fn set_gear(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let level = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.equals(level, u.get(this, "_gear")?) {
            return Ok(Undefined);
        }
        u.set(this, "_gear", level)?;
        u.send(this, "wantForm", &[])?;
        Ok(Undefined)
    }

    fn signed_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let account = u.coerce(Value::arg(args, 0), Kind::String);
        if (!u.get(this, "_account")?.missing()) && (!u.equals(account, u.get(this, "_account")?)) {
            u.set(this, "_form", Null)?;
            u.send(u.get(this, "createView")?, "notMade", &[])?;
        }
        u.set(this, "_account", account)?;
        if (!(u.truth(u.send(this, "poolIn", &[])?))) && (u.get(this, "_poolPages")?.missing()) {
            u.send(this, "askPool", &[])?;
        }
        u.send(this, "wantForm", &[])?;
        Ok(Undefined)
    }

    fn retitle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_tabText", u.text(""))?;
        u.send(this, "tabLabel", &[])?;
        Ok(Undefined)
    }

    fn tab_chosen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ours = Flag(u.truth(Value::arg(args, 0)));
        if !u.equals(ours, u.get(this, "_shown")?) {
            u.send(this, "show", &[ours])?;
        }
        Ok(Undefined)
    }

    fn play_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let lobby = Value::arg(args, 0);
        let on = Flag(u.truth(Value::arg(args, 1)));
        u.set(this, "_lobby", lobby)?;
        u.set(this, "_nativePlay", on)?;
        if !(u.truth(u.path(this, &["_timer", "running"])?)) {
            u.send(u.get(this, "_timer")?, "start", &[])?;
            u.send(
                this,
                "ask",
                &[
                    u.get(u.class("survarium.rooms.RoomsWire")?, "STATE")?,
                    Number(1.0),
                ],
            )?;
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "lobbyLive",
                &[],
            )?;
        }
        u.send(this, "applyPlay", &[])?;
        Ok(Undefined)
    }

    fn play_lit(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut lobby = Null;
        match (|| -> Reply<Option<Value>> {
            lobby = if !u.get(this, "_lobby")?.missing() {
                u.get(this, "_lobby")?
            } else {
                u.cast(u.get(this, "parent")?, u.class("LobbyMenu")?)
            };
            Ok(Some(Flag(u.truth({
                let test = {
                    let test = {
                        let test = Flag(!lobby.missing());
                        if !u.truth(test) {
                            test
                        } else {
                            u.path(lobby, &["statusPanel", "playBtn", "enabled"])?
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!(u.truth(u.send(this, "leavesRoom", &[])?)))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(!(u.truth(u.send(this, "leavesQueue", &[])?)))
                }
            }))))
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Flag(false))
    }

    fn kits_changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "applyPlay", &[])?;
        if ((u.truth(u.get(this, "_shown")?)) && (u.equals(u.get(this, "_view")?, u.text("list"))))
            && (u.get(this, "_offer")?.missing())
        {
            u.send(this, "render", &[])?;
        }
        Ok(Undefined)
    }

    fn leave_room(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_playAskedAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(this, "applyPlay", &[])?;
        u.send(
            this,
            "ask",
            &[
                u.get(u.class("survarium.rooms.RoomsWire")?, "LEAVE")?,
                Number(1.0),
            ],
        )?;
        u.set(
            this,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(5000.0)),
        )?;
        Ok(Undefined)
    }

    fn leave_queue(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_playAskedAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(this, "applyPlay", &[])?;
        u.send(
            this,
            "ask",
            &[
                u.get(u.class("survarium.rooms.RoomsWire")?, "UNQUEUE")?,
                Number(1.0),
            ],
        )?;
        u.set(
            this,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(5000.0)),
        )?;
        Ok(Undefined)
    }

    fn played(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(10000.0)),
        )?;
        u.set(this, "_askedAt", Number(-100000.0))?;
        u.send(
            this,
            "ask",
            &[
                u.get(u.class("survarium.rooms.RoomsWire")?, "STATE")?,
                Number(1.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn hides_search(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(!u.get(this, "_room")?.missing());
                if u.truth(test) {
                    test
                } else {
                    Flag(!u.equals(u.get(this, "_playAskedAt")?, Number(0.0)))
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.builtin(Builtin::Time, &[])?,
                    u.get(this, "_fastUntil")?,
                    Comparison::Less,
                ))
            }
        })))
    }

    fn enter_modals_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(u.get(outer, "$this")?, "show", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn enter_modals_callback_2(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.path(outer, &["$this", "_shown"])?;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.send(u.get(outer, "$this")?, "resultsUp", &[])?)))
            }
        })))
    }

    fn enter_modals(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        u.send(
            u.class("survarium.controls.Modals")?,
            "open",
            &[
                this,
                Number(0.0),
                u.bind(scope, enter_modals_callback),
                u.bind(scope, enter_modals_callback_2),
            ],
        )?;
        Ok(Undefined)
    }

    fn enter_offer_modal_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        if !u.path(outer, &["$this", "_offer"])?.missing() {
            u.send(u.get(outer, "$this")?, "onOfferExit", &[Null])?;
        }
        Ok(Undefined)
    }

    fn enter_offer_modal_callback_2(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(!u.path(outer, &["$this", "_offer"])?.missing());
                if !u.truth(test) {
                    test
                } else {
                    u.path(outer, &["$this", "_shown"])?
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.send(u.get(outer, "$this")?, "resultsUp", &[])?)))
            }
        })))
    }

    fn enter_offer_modal(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        u.send(
            u.class("survarium.controls.Modals")?,
            "open",
            &[
                u.get(this, "_offerModal")?,
                Number(0.0),
                u.bind(scope, enter_offer_modal_callback),
                u.bind(scope, enter_offer_modal_callback_2),
            ],
        )?;
        Ok(Undefined)
    }

    fn set_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(text, u.get(this, "_tabText")?) {
            return Ok(Undefined);
        }
        u.set(this, "_tabText", text)?;
        if !u
            .get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?
            .missing()
        {
            u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?,
                "setRoomsTab",
                &[text],
            )?;
        }
        Ok(Undefined)
    }

    fn on_frame(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u
            .get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?
            .missing()
        {
            u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?,
                "followClanTab",
                &[if !u.equals(u.get(this, "_tabText")?, u.text("")) {
                    u.get(this, "_tabText")?
                } else {
                    u.send(this, "say", &[u.text("st_srp_rooms_servers")])?
                }],
            )?;
        }
        u.send(this, "watchWindows", &[])?;
        if !u
            .get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?
            .missing()
        {
            u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?,
                "paintRoomsTab",
                &[u.send(this, "marked", &[])?],
            )?;
        }
        u.send(this, "overPanels", &[])?;
        u.send(u.get(this, "roomView")?, "alertNear", &[])?;
        u.send(this, "applyPlay", &[Flag(true)])?;
        u.send(this, "syncChatTab", &[])?;
        Ok(Undefined)
    }

    fn results_closed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u
            .get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?
            .missing()
        {
            u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?,
                "selectRoomsTab",
                &[u.get(this, "_shown")?],
            )?;
        }
        Ok(Undefined)
    }

    fn match_over(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "dropChatTab", &[])?;
        Ok(Undefined)
    }

    fn sync_chat_tab(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let key = Number(f64::from(u.int(if !u.get(this, "_room")?.missing() {
            Number(f64::from(u.int(u.path(this, &["_room", "key"])?)))
        } else {
            Number(0.0)
        })));
        if (u.equals(key, u.get(this, "_chatKey")?)) || (u.get(this, "_lobby")?.missing()) {
            return Ok(Undefined);
        }
        u.send(this, "dropChatTab", &[])?;
        if u.equals(key, Number(0.0)) {
            return Ok(Undefined);
        }
        u.set(this, "_chatKey", key)?;
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.get(this, "_lobby")?,
                "add_tab",
                &[u.record(&[
                    ("id", Number(1000000.0)),
                    (
                        "name",
                        u.send(this, "say", &[u.text("st_srp_rooms_room_chat")])?,
                    ),
                    ("channels", u.list(&[Number(10.0)])),
                    ("channel_to_send", Number(10.0)),
                    ("closable", Flag(false)),
                    ("save_history", Flag(true)),
                ])],
            )?;
            u.send(
                this,
                "ask",
                &[
                    u.get(u.class("survarium.rooms.RoomsWire")?, "CHAT")?,
                    Number(1.0),
                ],
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn ask_friend_rooms(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let answer = Value::arg(args, 0);
        u.set(this, "_friendRooms", answer)?;
        u.send(
            u.class("survarium.rooms.RoomsWire")?,
            "send",
            &[
                u.get(u.class("survarium.rooms.RoomsWire")?, "FRIEND_ROOMS")?,
                Number(1.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn take_friend_rooms(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        let mut f: Value;
        let answer = u.get(this, "_friendRooms")?;
        u.set(this, "_friendRooms", Null)?;
        if answer.missing() {
            return Ok(Undefined);
        }
        let rooms = u.list(&[]);
        let mut i = Number(f64::from(u.int(Number(1.0))));
        while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            f = u.send(
                u.class("survarium.rooms.RoomsWire")?,
                "fields",
                &[u.at(rows, i)?],
            )?;
            if u.compare(u.get(f, "length")?, Number(5.0), Comparison::GreaterEqual) {
                u.send(
                    rooms,
                    "push",
                    &[u.record(&[
                        ("account", Number(u.number(u.at(f, Number(0.0))?))),
                        ("key", Number(f64::from(u.int(u.at(f, Number(1.0))?)))),
                        ("players", Number(f64::from(u.int(u.at(f, Number(2.0))?)))),
                        ("size", Number(f64::from(u.int(u.at(f, Number(3.0))?)))),
                        (
                            "kind",
                            if u.equals(u.at(f, Number(4.0))?, u.text("1")) {
                                Number(1.0)
                            } else {
                                Number(0.0)
                            },
                        ),
                    ])],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.call(answer, &[rooms])?;
        Ok(Undefined)
    }

    fn join_friend(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        if !(u.truth(u.get(this, "_shown")?)) {
            u.send(this, "show", &[Flag(true)])?;
        }
        u.set(this, "_view", u.text("list"))?;
        u.set(this, "_code", Number(0.0))?;
        u.send(u.get(this, "listView")?, "joinFriend", &[room])?;
        Ok(Undefined)
    }

    fn ask_list(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_listAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(
            this,
            "ask",
            &[
                u.get(u.class("survarium.rooms.RoomsWire")?, "LIST")?,
                Number(32.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn drop_chat_tab(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.equals(u.get(this, "_chatKey")?, Number(0.0))) || (u.get(this, "_lobby")?.missing()) {
            return Ok(Undefined);
        }
        u.set(this, "_chatKey", Number(0.0))?;
        match (|| -> Reply<Option<Value>> {
            u.send(u.get(this, "_lobby")?, "remove_tab", &[Number(1000000.0)])?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn over_panels(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!(u.truth(u.get(this, "_shown")?))) || (u.get(this, "parent")?.missing()) {
            return Ok(Undefined);
        }
        let lobby = u.cast(u.get(this, "parent")?, u.class("LobbyMenu")?);
        if !lobby.missing() {
            u.send(lobby, "layerRoomsWindow", &[this])?;
        }
        Ok(Undefined)
    }

    fn apply_play(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let each = Flag(u.truth(args.first().copied().unwrap_or(Flag(false))));

        let mut leaving = Flag(false);
        let mut queued = Flag(false);
        let mut asking = Flag(false);
        let lobby = if !u.get(this, "_lobby")?.missing() {
            u.get(this, "_lobby")?
        } else {
            u.cast(u.get(this, "parent")?, u.class("LobbyMenu")?)
        };
        if lobby.missing() {
            return Ok(Undefined);
        }
        match (|| -> Reply<Option<Value>> {
            leaving = Flag(u.truth(u.send(this, "leavesRoom", &[])?));
            queued = Flag(u.truth({
                let test = Flag(!(u.truth(leaving)));
                if !u.truth(test) {
                    test
                } else {
                    u.send(this, "leavesQueue", &[])?
                }
            }));
            asking = Flag(u.truth({
                let test = Flag(!u.equals(u.get(this, "_playAskedAt")?, Number(0.0)));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        Number(
                            (u.number(u.builtin(Builtin::Time, &[])?))
                                - (u.number(u.get(this, "_playAskedAt")?)),
                        ),
                        Number(6000.0),
                        Comparison::Less,
                    ))
                }
            }));
            u.send(
                u.get(lobby, "statusPanel")?,
                "showRoomsPlay",
                &[
                    leaving,
                    queued,
                    asking,
                    each,
                    u.get(this, "_nativePlay")?,
                    u.send(
                        this,
                        "say",
                        &[if u.truth(leaving) {
                            u.text("st_srp_rooms_leave_room")
                        } else {
                            u.text("st_srp_rooms_leave_queue")
                        }],
                    )?,
                ],
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn say(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let key = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[key],
            )?,
            Kind::String,
        ))
    }

    fn level_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let level = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.send(u.class("survarium.rooms.RoomsText")?, "levelName", &[level])?,
            Kind::String,
        ))
    }

    fn weather_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let weather = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.send(
                u.class("survarium.rooms.RoomsText")?,
                "weatherName",
                &[weather],
            )?,
            Kind::String,
        ))
    }

    fn mode_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.send(u.class("survarium.rooms.RoomsText")?, "modeName", &[mode])?,
            Kind::String,
        ))
    }

    fn bots_off(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.send(this, "poolIn", &[])?;
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.get(u.send(this, "botSizes", &[])?, "length")?,
                    Number(0.0),
                ))
            }
        })))
    }

    fn new_room_with_bots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_shown")?)) {
            u.send(this, "show", &[Flag(true)])?;
        }
        u.send(u.get(this, "createView")?, "onNewWithBots", &[])?;
        Ok(Undefined)
    }

    fn quick_play(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_code", Number(0.0))?;
        u.set(this, "_steps", u.list(&[]))?;
        u.send(u.get(this, "createView")?, "notMade", &[])?;
        u.set(
            this,
            "_openedByPlayAt",
            if u.truth(u.get(this, "_shown")?) {
                Number(0.0)
            } else {
                u.send(
                    u.class("Math")?,
                    "max",
                    &[Number(1.0), u.builtin(Builtin::Time, &[])?],
                )?
            },
        )?;
        if !(u.truth(u.get(this, "_shown")?)) {
            u.send(this, "show", &[Flag(true)])?;
        }
        u.set(
            this,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(10000.0)),
        )?;
        u.set(this, "_playAskedAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(this, "applyPlay", &[])?;
        if (u.get(this, "_room")?.missing()) && (u.equals(u.get(this, "_queueKey")?, Number(0.0))) {
            u.set(this, "_offer", Null)?;
            u.set(
                this,
                "_offerAsk",
                u.record(&[
                    ("room", Null),
                    ("play", Flag(true)),
                    ("at", u.builtin(Builtin::Time, &[])?),
                ]),
            )?;
            u.send(
                this,
                "ask",
                &[
                    u.get(u.class("survarium.rooms.RoomsWire")?, "OFFER")?,
                    Number(1.0),
                ],
            )?;
        } else {
            u.send(
                this,
                "ask",
                &[
                    u.get(u.class("survarium.rooms.RoomsWire")?, "PLAY")?,
                    Number(1.0),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn results_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut screen = Null;
        match (|| -> Reply<Option<Value>> {
            screen = if !u.get(this, "_lobby")?.missing() {
                u.cast(
                    u.at(u.get(this, "_lobby")?, u.text("victory_screen"))?,
                    u.class("DisplayObject")?,
                )
            } else {
                Null
            };
            Ok(Some(Flag(u.truth({
                let test = {
                    let test = Flag(!screen.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        u.get(screen, "visible")?
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.get(screen, "stage")?.missing())
                }
            }))))
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Flag(false))
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if !(u.truth(value)) {
            u.send(this, "releaseInputFocus", &[])?;
            u.set(this, "_offer", Null)?;
            u.set(this, "_openedByPlayAt", Number(0.0))?;
        }
        u.set(this, "_shown", value)?;
        u.set(this, "visible", value)?;
        if u.truth(value) {
            u.send(this, "enterModals", &[])?;
        } else {
            u.send(u.class("survarium.controls.Modals")?, "leave", &[this])?;
            u.send(
                u.class("survarium.controls.Modals")?,
                "leave",
                &[u.get(this, "_offerModal")?],
            )?;
        }
        if ((u.truth(value)) && (!(u.truth(u.get(this, "_keys")?))))
            && (!u.get(this, "stage")?.missing())
        {
            u.set(this, "_keys", Flag(true))?;
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
                    u.path(this, &["listView", "onKey"])?,
                    Flag(false),
                    Number(0.0),
                    Flag(false),
                ],
            )?;
        }
        if (!u
            .get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?
            .missing())
            && (!(u.truth(u.send(this, "resultsUp", &[])?)))
        {
            u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "topMenu")?,
                "selectRoomsTab",
                &[value],
            )?;
        }
        if u.truth(value) {
            if !u.get(this, "_room")?.missing() {
                u.set(this, "_view", u.text("room"))?;
            } else if u.equals(u.get(this, "_view")?, u.text("room")) {
                u.set(this, "_view", u.text("list"))?;
            }
            u.send(this, "toTop", &[])?;
            u.set(this, "_askedAt", Number(-100000.0))?;
            u.set(this, "_listAt", Number(-100000.0))?;
            u.send(this, "onTimer", &[Null])?;
        }
        u.send(this, "layout", &[])?;
        u.send(this, "render", &[])?;
        Ok(Undefined)
    }

    fn to_top(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "parent")?.missing() {
            u.send(
                u.get(this, "parent")?,
                "setChildIndex",
                &[
                    this,
                    Number((u.number(u.path(this, &["parent", "numChildren"])?)) - (1.0)),
                ],
            )?;
        }
        u.send(this, "overPanels", &[])?;
        Ok(Undefined)
    }

    fn watch_windows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut w: Value;
        let mut open: Value;
        if (u.get(this, "_lobby")?.missing()) || (u.get(this, "parent")?.missing()) {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(
                u.class("survarium.rooms.RoomsWindow")?,
                &["WINDOWS", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            w = Null;
            match (|| -> Reply<Option<Value>> {
                w = u.cast(
                    u.at(
                        u.get(this, "_lobby")?,
                        u.at(
                            u.get(u.class("survarium.rooms.RoomsWindow")?, "WINDOWS")?,
                            i,
                        )?,
                    )?,
                    u.class("DisplayObject")?,
                );
                Ok(None)
            })() {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => (),
                Err(fault) if fault.fatal() => return Err(fault),
                Err(_) => {}
            }

            open = Flag(u.truth({
                let test = {
                    let test = Flag(!w.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        u.get(w, "visible")?
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(!u.get(w, "stage")?.missing())
                }
            }));
            if ((u.truth(open))
                && (!u.equals(
                    u.at(
                        u.get(this, "_windowsSeen")?,
                        u.at(
                            u.get(u.class("survarium.rooms.RoomsWindow")?, "WINDOWS")?,
                            i,
                        )?,
                    )?,
                    Flag(true),
                )))
                && (u.truth(u.get(this, "_shown")?))
            {
                u.send(this, "show", &[Flag(false)])?;
            }
            u.put(
                u.get(this, "_windowsSeen")?,
                u.at(
                    u.get(u.class("survarium.rooms.RoomsWindow")?, "WINDOWS")?,
                    i,
                )?,
                open,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut k = Number(f64::NAN);
        let mut w = Number(0.0);
        let mut h = Number(0.0);
        match (|| -> Reply<Option<Value>> {
            k = Number(u.number(u.send(
                u.class("Math")?,
                "min",
                &[
                    Number(
                        (u.number(u.get(u.class("MainScene")?, "stageWidth")?))
                            / (u.number(
                                u.get(u.class("survarium.rooms.RoomsWindow")?, "DESIGN_W")?,
                            )),
                    ),
                    Number(
                        (u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                            / (u.number(
                                u.get(u.class("survarium.rooms.RoomsWindow")?, "DESIGN_H")?,
                            )),
                    ),
                ],
            )?));
            u.set(this, "scaleX", k)?;
            u.set(this, "scaleY", k)?;
            w = Number(f64::from(u.int(Number(f64::from(u.int(Number(
                ((u.number(u.get(u.class("survarium.rooms.RoomsWindow")?, "DESIGN_W")?))
                    - (u.number(u.get(u.class("survarium.rooms.RoomsWindow")?, "LEFT")?)))
                    - (u.number(u.get(u.class("survarium.rooms.RoomsWindow")?, "RIGHT")?)),
            )))))));
            h = Number(f64::from(u.int(Number(f64::from(u.int(Number(
                (((u.number(u.path(this, &["_panel", "y"])?))
                    - (u.number(u.get(u.class("survarium.rooms.RoomsWindow")?, "BOTTOM_GAP")?)))
                    / (u.number(k)))
                    - (u.number(u.get(u.class("survarium.rooms.RoomsWindow")?, "TOP")?)),
            )))))));
            if u.compare(
                h,
                u.get(u.class("survarium.rooms.RoomsWindow")?, "MIN_H")?,
                Comparison::Less,
            ) {
                h = Number(f64::from(
                    u.int(u.get(u.class("survarium.rooms.RoomsWindow")?, "MIN_H")?),
                ));
            }
            if (!u.equals(w, u.path(this, &["look", "_w"])?))
                || (!u.equals(h, u.path(this, &["look", "_h"])?))
            {
                u.set(u.get(this, "look")?, "_w", w)?;
                u.set(u.get(this, "look")?, "_h", h)?;
                u.send(this, "render", &[])?;
            }
            u.set(
                this,
                "x",
                Number(f64::from(u.int(Number(
                    (u.number(u.get(u.class("survarium.rooms.RoomsWindow")?, "LEFT")?))
                        * (u.number(k)),
                )))),
            )?;
            u.set(
                this,
                "y",
                Number(f64::from(u.int(Number(
                    ((u.number(u.path(this, &["_panel", "y"])?))
                        - (u.number(
                            u.get(u.class("survarium.rooms.RoomsWindow")?, "BOTTOM_GAP")?,
                        )))
                        - ((u.number(u.path(this, &["look", "_h"])?)) * (u.number(k))),
                )))),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn leaves_room(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_room")?.missing() {
            return Ok(Flag(false));
        }
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_room", "members", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if (u.truth(u.get(u.at(u.path(this, &["_room", "members"])?, i)?, "me")?))
                && (u.truth(u.get(u.at(u.path(this, &["_room", "members"])?, i)?, "inMatch")?))
            {
                return Ok(Flag(false));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Flag(true))
    }

    fn leaves_queue(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.get(this, "_room")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "_queueKey")?, Number(0.0)))
            }
        })))
    }

    fn marked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "_room")?.missing());
            if u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "_queueKey")?, Number(0.0)))
            }
        })))
    }

    fn ask(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let start = Number(f64::from(u.int(Value::arg(args, 0))));
        let count = Number(f64::from(u.int(Value::arg(args, 1))));
        u.set(this, "_askedAt", u.builtin(Builtin::Time, &[])?)?;
        if u.equals(
            start,
            u.get(u.class("survarium.rooms.RoomsWire")?, "STATE")?,
        ) {
            u.set(this, "_stateAskedAt", u.get(this, "_askedAt")?)?;
        }
        u.send(
            u.class("survarium.rooms.RoomsWire")?,
            "send",
            &[start, count],
        )?;
        Ok(Undefined)
    }

    fn on_timer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_now", u.builtin(Builtin::Time, &[])?)?;
        if ((u.compare(
            u.path(this, &["_steps", "length"])?,
            Number(0.0),
            Comparison::Greater,
        )) && (u.compare(
            Number((u.number(u.get(this, "_now")?)) - (u.number(u.get(this, "_stepsAt")?))),
            Number(6000.0),
            Comparison::Greater,
        ))) || ((!u.equals(u.get(this, "_busyAt")?, Number(0.0)))
            && (u.compare(
                Number((u.number(u.get(this, "_now")?)) - (u.number(u.get(this, "_busyAt")?))),
                Number(6000.0),
                Comparison::Greater,
            )))
        {
            u.set(this, "_steps", u.list(&[]))?;
            u.set(this, "_busyAt", Number(0.0))?;
            if u.truth(u.get(this, "_shown")?) {
                u.send(this, "render", &[])?;
            }
        }
        if (!u.get(this, "_offerAsk")?.missing())
            && (u.compare(
                Number(
                    (u.number(u.get(this, "_now")?))
                        - (u.number(u.path(this, &["_offerAsk", "at"])?)),
                ),
                Number(6000.0),
                Comparison::GreaterEqual,
            ))
        {
            u.set(this, "_offerAsk", Null)?;
        }
        if (!u.equals(u.get(this, "_playAskedAt")?, Number(0.0)))
            && (u.compare(
                Number((u.number(u.get(this, "_now")?)) - (u.number(u.get(this, "_playAskedAt")?))),
                Number(6000.0),
                Comparison::GreaterEqual,
            ))
        {
            u.set(this, "_playAskedAt", Number(0.0))?;
            u.send(this, "applyPlay", &[])?;
        }
        let fast = Flag(u.compare(
            u.get(this, "_now")?,
            u.get(this, "_fastUntil")?,
            Comparison::Less,
        ));
        if ((!(u.truth(u.send(this, "poolIn", &[])?)))
            && (u.equals(u.path(this, &["_steps", "length"])?, Number(0.0))))
            && (u.compare(
                Number((u.number(u.get(this, "_now")?)) - (u.number(u.get(this, "_poolAskedAt")?))),
                Number(3000.0),
                Comparison::GreaterEqual,
            ))
        {
            u.send(this, "askPool", &[])?;
            return Ok(Undefined);
        }
        if (((u.truth(u.get(this, "_formWanted")?)) && (u.truth(u.send(this, "poolIn", &[])?)))
            && (u.equals(u.path(this, &["_steps", "length"])?, Number(0.0))))
            && (u.compare(
                Number((u.number(u.get(this, "_now")?)) - (u.number(u.get(this, "_formAskedAt")?))),
                Number(3000.0),
                Comparison::GreaterEqual,
            ))
        {
            u.send(this, "askForm", &[])?;
            return Ok(Undefined);
        }
        if u.equals(u.path(this, &["_steps", "length"])?, Number(0.0)) {
            if (((!u.get(this, "_room")?.missing()) || (u.truth(fast)))
                || (!u.equals(u.get(this, "_queueKey")?, Number(0.0))))
                || ((u.truth(u.get(this, "_shown")?))
                    && (u.equals(u.get(this, "_view")?, u.text("room"))))
            {
                if u.compare(
                    Number((u.number(u.get(this, "_now")?)) - (u.number(u.get(this, "_askedAt")?))),
                    if u.truth(fast) {
                        Number(1000.0)
                    } else {
                        Number(2000.0)
                    },
                    Comparison::GreaterEqual,
                ) {
                    u.send(
                        this,
                        "ask",
                        &[
                            u.get(u.class("survarium.rooms.RoomsWire")?, "STATE")?,
                            Number(1.0),
                        ],
                    )?;
                } else if (((!u.get(this, "_room")?.missing())
                    && (u.truth(u.get(this, "_shown")?)))
                    && (u.equals(u.get(this, "_view")?, u.text("list"))))
                    && (u.compare(
                        Number(
                            (u.number(u.get(this, "_now")?)) - (u.number(u.get(this, "_listAt")?)),
                        ),
                        Number(3000.0),
                        Comparison::GreaterEqual,
                    ))
                {
                    u.send(this, "askList", &[])?;
                }
            } else if ((u.truth(u.get(this, "_shown")?))
                && (u.equals(u.get(this, "_view")?, u.text("list"))))
                && (u.compare(
                    Number((u.number(u.get(this, "_now")?)) - (u.number(u.get(this, "_listAt")?))),
                    Number(3000.0),
                    Comparison::GreaterEqual,
                ))
            {
                u.set(this, "_listAt", u.get(this, "_now")?)?;
                u.send(
                    this,
                    "ask",
                    &[
                        u.get(u.class("survarium.rooms.RoomsWire")?, "LIST")?,
                        Number(32.0),
                    ],
                )?;
            } else if u.compare(
                Number(
                    (u.number(u.get(this, "_now")?)) - (u.number(u.get(this, "_stateAskedAt")?)),
                ),
                if u.truth(u.get(this, "_stateKnown")?) {
                    Number(5000.0)
                } else {
                    Number(2000.0)
                },
                Comparison::GreaterEqual,
            ) {
                u.send(
                    this,
                    "ask",
                    &[
                        u.get(u.class("survarium.rooms.RoomsWire")?, "STATE")?,
                        Number(1.0),
                    ],
                )?;
            }
            if (u.truth(u.get(this, "_shown")?))
                && ((u.equals(u.get(this, "_view")?, u.text("list")))
                    || (u.equals(u.get(this, "_view")?, u.text("room"))))
            {
                u.send(this, "askMembers", &[Flag(false)])?;
            }
        }
        u.send(this, "tabLabel", &[])?;
        if (u.truth(u.get(this, "_shown")?)) && (u.equals(u.get(this, "_view")?, u.text("room"))) {
            u.send(u.get(this, "roomView")?, "banner", &[])?;
        }
        Ok(Undefined)
    }

    fn ask_pool(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_poolAskedAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(
            this,
            "ask",
            &[
                u.get(u.class("survarium.rooms.RoomsWire")?, "POOL")?,
                Number(255.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn pool_in(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.compare(
            u.get(this, "_poolTotal")?,
            Number(0.0),
            Comparison::GreaterEqual,
        )))
    }

    fn want_form(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_formWanted", Flag(true))?;
        if (u.truth(u.send(this, "poolIn", &[])?))
            && (u.equals(u.path(this, &["_steps", "length"])?, Number(0.0)))
        {
            u.send(this, "askForm", &[])?;
        }
        Ok(Undefined)
    }

    fn ask_form(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_formAskedAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(
            this,
            "ask",
            &[
                u.get(u.class("survarium.rooms.RoomsWire")?, "SETTINGS")?,
                Number(1.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn next(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            u.path(this, &["_steps", "length"])?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.set(this, "_stepsAt", u.builtin(Builtin::Time, &[])?)?;
            u.send(
                this,
                "ask",
                &[
                    Number(f64::from(u.int(u.send(
                        u.get(this, "_steps")?,
                        "shift",
                        &[],
                    )?))),
                    Number(1.0),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn settle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!u.equals(u.get(this, "_busyAt")?, Number(0.0)))
            && (u.equals(u.path(this, &["_steps", "length"])?, Number(0.0)))
        {
            u.set(this, "_busyAt", Number(0.0))?;
            u.set(this, "_redraw", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn take_pool(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let head = Value::arg(args, 0);
        let rows = Value::arg(args, 1);

        let mut n: Value;

        let mut j: Value;
        let mut p: Value;
        let mut offered: Value;
        let sizes: Value;
        let mut bs: Value;
        let page = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(head, Number(3.0))?)))),
        ));
        u.set(this, "_poolAskedAt", u.builtin(Builtin::Time, &[])?)?;
        if u.equals(page, Number(0.0)) {
            u.set(
                this,
                "_poolPages",
                u.construct(
                    u.class("Array")?,
                    &[u.send(
                        u.class("survarium.rooms.RoomsWire")?,
                        "poolPages",
                        &[
                            Number(f64::from(u.int(u.at(head, Number(2.0))?))),
                            Number((u.number(u.get(rows, "length")?)) - (1.0)),
                        ],
                    )?],
                )?,
            )?;
            n = Number(f64::from(u.int(Number(1.0))));
            while u.compare(
                n,
                u.path(this, &["_poolPages", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                u.send(
                    this,
                    "ask",
                    &[
                        u.plus(u.get(u.class("survarium.rooms.RoomsWire")?, "POOL")?, n),
                        Number(255.0),
                    ],
                )?;
                n = Number(f64::from(u.int(Number((u.number(n)) + 1.0))));
            }
        }
        if (u.get(this, "_poolPages")?.missing())
            || (u.compare(
                page,
                u.path(this, &["_poolPages", "length"])?,
                Comparison::GreaterEqual,
            ))
        {
            return Ok(Undefined);
        }
        u.put(u.get(this, "_poolPages")?, page, rows)?;
        let mut k = Number(0.0);
        while u.compare(
            k,
            u.path(this, &["_poolPages", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.at(u.get(this, "_poolPages")?, k)?.missing() {
                return Ok(Undefined);
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        let first = Flag(!(u.truth(u.send(this, "poolIn", &[])?)));
        u.set(this, "_pool", u.list(&[]))?;
        u.set(this, "_onlyShown", u.list(&[]))?;
        k = Number(0.0);
        while u.compare(
            k,
            u.path(this, &["_poolPages", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            j = Number(f64::from(u.int(Number(1.0))));
            while u.compare(
                j,
                u.get(u.at(u.get(this, "_poolPages")?, k)?, "length")?,
                Comparison::Less,
            ) {
                u.iteration()?;
                p = u.send(
                    u.class("survarium.rooms.RoomsWire")?,
                    "fields",
                    &[u.at(u.at(u.get(this, "_poolPages")?, k)?, j)?],
                )?;
                if u.compare(u.get(p, "length")?, Number(6.0), Comparison::Less) {
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
                    continue;
                }
                offered = Flag(u.truth({
                    let test = Flag(u.compare(u.get(p, "length")?, Number(8.0), Comparison::Less));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(u.at(p, Number(7.0))?, u.text("0")))
                    }
                }));
                u.send(
                    if u.truth(offered) {
                        u.get(this, "_pool")?
                    } else {
                        u.get(this, "_onlyShown")?
                    },
                    "push",
                    &[u.record(&[
                        ("index", Number(f64::from(u.int(u.at(p, Number(0.0))?)))),
                        ("map", Number(f64::from(u.int(u.at(p, Number(1.0))?)))),
                        ("level", Number(f64::from(u.int(u.at(p, Number(2.0))?)))),
                        ("weather", Number(f64::from(u.int(u.at(p, Number(3.0))?)))),
                        ("mode", Number(f64::from(u.int(u.at(p, Number(4.0))?)))),
                        ("extra", Flag(u.equals(u.at(p, Number(5.0))?, u.text("1")))),
                        ("bots", Flag(u.equals(u.at(p, Number(6.0))?, u.text("1")))),
                    ])],
                )?;
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        u.set(this, "_poolPages", Null)?;
        u.set(
            this,
            "_poolTotal",
            Number(f64::from(u.int(u.at(head, Number(2.0))?))),
        )?;
        if u.compare(u.get(head, "length")?, Number(5.0), Comparison::Greater) {
            u.set(this, "_botSizes", u.list(&[]))?;
            sizes = u.send(u.string(u.at(head, Number(4.0))?), "split", &[u.text(".")])?;
            bs = Number(0.0);
            while u.compare(bs, u.get(sizes, "length")?, Comparison::Less) {
                u.iteration()?;
                if u.compare(
                    Number(f64::from(u.int(u.at(sizes, bs)?))),
                    Number(0.0),
                    Comparison::Greater,
                ) {
                    u.send(
                        u.get(this, "_botSizes")?,
                        "push",
                        &[Number(f64::from(u.int(u.at(sizes, bs)?)))],
                    )?;
                }
                bs = Number(f64::from(u.int(Number((u.number(bs)) + 1.0))));
            }
            u.set(
                this,
                "_botSize",
                Number(f64::from(u.int(u.at(head, Number(5.0))?))),
            )?;
            if (u.compare(u.get(head, "length")?, Number(7.0), Comparison::Greater))
                && (!u.equals(u.at(head, Number(7.0))?, u.text("")))
            {
                u.set(
                    this,
                    "_ffaPlayers",
                    Number(f64::from(u.int(u.at(head, Number(7.0))?))),
                )?;
            }
        }
        if u.truth(first) {
            u.send(u.get(this, "createView")?, "poolCame", &[])?;
            if u.truth(u.get(this, "_formWanted")?) {
                u.send(this, "askForm", &[])?;
            }
        }
        if (u.equals(u.get(this, "_view")?, u.text("create")))
            || (u.equals(u.get(this, "_view")?, u.text("room")))
        {
            u.send(this, "render", &[])?;
        }
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);
        u.set(this, "_answeredAt", u.builtin(Builtin::Time, &[])?)?;
        u.set(this, "_redraw", Flag(false))?;
        u.send(this, "answerRows", &[rows])?;
        if (u.truth(u.get(this, "_redraw")?)) && (u.truth(u.get(this, "_shown")?)) {
            u.send(this, "render", &[])?;
        }
        u.set(this, "_redraw", Flag(false))?;
        Ok(Undefined)
    }

    fn answer_rows(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        let mut i: Value;
        let mut f: Value;
        let mut listed: Value;
        let mut to_play: Value;
        let mut sig: Value;
        let mut q: Value;
        let mut r0: Value;
        let bits: Value;
        let mut fb: Value;
        let mut fe: Value;
        let had: Value;
        let code: Value;
        let queue_key: Value;
        let queue_place: Value;
        let new_queue: Value;
        let new_code: Value;
        let was_room: Value;
        let was: Value;
        let mut squads: Value;
        let mut k: Value;
        let mut r: Value;
        let said: Value;
        let code_changed: Value;
        let parts: Value;
        let changed: Value;
        if ((rows.missing()) || (u.equals(u.get(rows, "length")?, Number(0.0))))
            || (u.at(rows, Number(0.0))?.missing())
        {
            return Ok(Undefined);
        }
        let head = u.send(
            u.class("survarium.rooms.RoomsWire")?,
            "fields",
            &[u.at(rows, Number(0.0))?],
        )?;
        if !u.equals(u.at(head, Number(0.0))?, u.text("S1")) {
            return Ok(Undefined);
        }
        let kind = u.coerce(u.at(head, Number(1.0))?, Kind::String);
        if (u.equals(kind, u.text("R"))) || (u.equals(kind, u.text("N"))) {
            u.set(this, "_stateKnown", Flag(true))?;
        }
        if (!u.equals(u.get(this, "_playAskedAt")?, Number(0.0)))
            && ((u.equals(kind, u.text("R"))) || (u.equals(kind, u.text("N"))))
        {
            u.set(this, "_playAskedAt", Number(0.0))?;
            u.send(this, "applyPlay", &[])?;
        }
        if u.equals(kind, u.text("L")) {
            u.set(
                this,
                "_total",
                Number(f64::from(u.int(u.at(head, Number(2.0))?))),
            )?;
            u.set(this, "_rooms", u.list(&[]))?;
            i = Number(f64::from(u.int(Number(1.0))));
            while u.compare(i, u.get(rows, "length")?, Comparison::Less) {
                u.iteration()?;
                f = u.send(
                    u.class("survarium.rooms.RoomsWire")?,
                    "fields",
                    &[u.at(rows, i)?],
                )?;
                listed = u.record(&[
                    ("key", Number(f64::from(u.int(u.at(f, Number(0.0))?)))),
                    ("level", Number(f64::from(u.int(u.at(f, Number(1.0))?)))),
                    ("max", Number(f64::from(u.int(u.at(f, Number(2.0))?)))),
                    ("size", Number(f64::from(u.int(u.at(f, Number(3.0))?)))),
                    ("players", Number(f64::from(u.int(u.at(f, Number(4.0))?)))),
                    ("phase", Number(f64::from(u.int(u.at(f, Number(5.0))?)))),
                    ("secs", Number(f64::from(u.int(u.at(f, Number(6.0))?)))),
                    ("map", Number(f64::from(u.int(u.at(f, Number(7.0))?)))),
                    (
                        "kind",
                        u.send(
                            u.class("survarium.rooms.RoomsWire")?,
                            "listKind",
                            &[u.at(f, Number(8.0))?],
                        )?,
                    ),
                    ("name", u.at(f, Number(9.0))?),
                    (
                        "standingBots",
                        Number(f64::from(u.int(u.at(f, Number(10.0))?))),
                    ),
                    ("free", Number(f64::from(u.int(u.at(f, Number(11.0))?)))),
                    (
                        "rosterFull",
                        Flag(u.equals(
                            Number(f64::from(u.int(u.at(f, Number(11.0))?))),
                            Number(0.0),
                        )),
                    ),
                    (
                        "ownPlayers",
                        if u.compare(u.get(f, "length")?, Number(12.0), Comparison::Greater) {
                            Number(f64::from(u.int(u.at(f, Number(12.0))?)))
                        } else {
                            Number(0.0)
                        },
                    ),
                ]);
                to_play = Number(f64::from(u.int(
                    if u.compare(u.get(f, "length")?, Number(13.0), Comparison::Greater) {
                        Number(f64::from(u.int(u.at(f, Number(13.0))?)))
                    } else {
                        if ((u.equals(u.get(listed, "phase")?, Number(2.0)))
                            && (u.truth(u.send(
                                u.class("survarium.constants.RoomKind")?,
                                "hasBots",
                                &[u.get(listed, "kind")?],
                            )?)))
                            && (u.equals(u.get(listed, "ownPlayers")?, Number(0.0)))
                        {
                            Number(0.0)
                        } else {
                            u.get(listed, "free")?
                        }
                    },
                )));
                u.set(
                    listed,
                    "open",
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            to_play,
                            u.send(
                                u.class("Math")?,
                                "max",
                                &[
                                    Number(0.0),
                                    Number(
                                        (u.number(u.send(
                                            u.class("survarium.rooms.RoomsLook")?,
                                            "places",
                                            &[listed],
                                        )?)) - (u.number(u.get(listed, "players")?)),
                                    ),
                                ],
                            )?,
                        ],
                    )?,
                )?;
                u.set(listed, "waits", {
                    let test =
                        Flag(u.compare(u.get(listed, "free")?, Number(0.0), Comparison::Greater));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(to_play, Number(0.0)))
                    }
                })?;
                u.send(u.get(this, "_rooms")?, "push", &[listed])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            sig = u.text("");
            q = Number(0.0);
            while u.compare(q, u.path(this, &["_rooms", "length"])?, Comparison::Less) {
                u.iteration()?;
                r0 = u.at(u.get(this, "_rooms")?, q)?;
                sig = u.coerce(
                    u.plus(
                        sig,
                        u.plus(
                            u.send(
                                u.list(&[
                                    u.get(r0, "key")?,
                                    u.get(r0, "level")?,
                                    u.get(r0, "max")?,
                                    u.get(r0, "size")?,
                                    u.get(r0, "players")?,
                                    u.get(r0, "phase")?,
                                    u.get(r0, "map")?,
                                    u.get(r0, "kind")?,
                                    u.get(r0, "name")?,
                                    u.get(r0, "standingBots")?,
                                    u.get(r0, "free")?,
                                    u.get(r0, "ownPlayers")?,
                                    u.get(r0, "open")?,
                                    u.get(r0, "waits")?,
                                ]),
                                "join",
                                &[u.text(",")],
                            )?,
                            u.text("|"),
                        ),
                    ),
                    Kind::String,
                );
                q = Number(f64::from(u.int(Number((u.number(q)) + 1.0))));
            }
            sig = u.coerce(u.plus(sig, u.get(this, "_total")?), Kind::String);
            sig = u.coerce(
                u.plus(
                    sig,
                    if u.truth(u.send(
                        u.class("survarium.player.LocalPlayerProfile")?,
                        "squadSoldier",
                        &[],
                    )?) {
                        u.text(";soldier")
                    } else {
                        u.text("")
                    },
                ),
                Kind::String,
            );
            if u.equals(u.get(this, "_view")?, u.text("list")) {
                if !u.equals(sig, u.get(this, "_listSig")?) {
                    u.send(this, "render", &[])?;
                } else {
                    u.send(u.get(this, "listView")?, "listTimes", &[])?;
                }
            }
            u.set(this, "_listSig", sig)?;
        } else if u.equals(kind, u.text("M")) {
            u.send(this, "takePool", &[head, rows])?;
        } else if u.equals(kind, u.text("F")) {
            bits = u.list(&[]);
            fb = Number(f64::from(u.int(Number(1.0))));
            while u.compare(fb, u.get(rows, "length")?, Comparison::Less) {
                u.iteration()?;
                fe = u.send(
                    u.class("survarium.rooms.RoomsWire")?,
                    "fields",
                    &[u.at(rows, fb)?],
                )?;
                if (u.equals(u.at(fe, Number(0.0))?, u.text("E")))
                    && (u.compare(u.get(fe, "length")?, Number(2.0), Comparison::Greater))
                {
                    u.put(
                        bits,
                        Number(f64::from(u.int(u.at(fe, Number(1.0))?))),
                        Number(f64::from(u.int(u.at(fe, Number(2.0))?) as u32)),
                    )?;
                }
                fb = Number(f64::from(u.int(Number((u.number(fb)) + 1.0))));
            }
            if u.truth(u.send(this, "poolIn", &[])?) {
                u.set(
                    this,
                    "_form",
                    u.send(u.get(this, "createView")?, "formOf", &[head, bits])?,
                )?;
                u.set(this, "_formWanted", Flag(false))?;
            }
        } else if (u.equals(kind, u.text("K"))) || (u.equals(kind, u.text("B"))) {
            u.send(this, "next", &[])?;
        } else if u.equals(kind, u.text("O")) {
            u.send(this, "takeOffer", &[head])?;
        } else if u.equals(kind, u.text("G")) {
            u.send(this, "takeMembers", &[head, rows])?;
        } else if u.equals(kind, u.text("Y")) {
            u.send(this, "takeFriendRooms", &[rows])?;
        } else if u.equals(kind, u.text("N")) {
            u.send(this, "settle", &[])?;
            had = Flag(!u.get(this, "_room")?.missing());
            u.set(this, "_room", Null)?;
            u.set(
                u.class("survarium.gsearch.LobbyGameLoad")?,
                "twist",
                Number(0.0),
            )?;
            u.set(this, "_roomSig", u.text(""))?;
            code = Number(f64::from(
                u.int(Number(f64::from(u.int(u.at(head, Number(2.0))?)))),
            ));
            queue_key = Number(f64::from(
                u.int(Number(f64::from(u.int(u.at(head, Number(3.0))?)))),
            ));
            queue_place = Number(f64::from(
                u.int(Number(f64::from(u.int(u.at(head, Number(4.0))?)))),
            ));
            new_queue = Flag(u.truth({
                let test = Flag(!u.equals(queue_key, u.get(this, "_queueKey")?));
                if u.truth(test) {
                    test
                } else {
                    Flag(!u.equals(queue_place, u.get(this, "_queuePlace")?))
                }
            }));
            u.set(this, "_queueKey", queue_key)?;
            u.set(this, "_queuePlace", queue_place)?;
            if u.compare(code, Number(0.0), Comparison::Greater) {
                u.send(u.get(this, "createView")?, "notMade", &[])?;
            }
            new_code =
                Flag(u.truth(u.send(this, "codeTold", &[code, rows, Flag(!(u.truth(had)))])?));
            u.send(this, "applyPlay", &[])?;
            if ((!u.equals(u.get(this, "_openedByPlayAt")?, Number(0.0)))
                && (u.equals(code, Number(15.0))))
                && (u.compare(
                    Number(
                        (u.number(u.builtin(Builtin::Time, &[])?))
                            - (u.number(u.get(this, "_openedByPlayAt")?)),
                    ),
                    u.get(u.class("survarium.rooms.RoomsWindow")?, "PLAY_OPEN_MS")?,
                    Comparison::Less,
                ))
            {
                u.set(this, "_openedByPlayAt", Number(0.0))?;
                u.set(this, "_code", Number(0.0))?;
                u.send(this, "applyPlay", &[])?;
                if u.truth(u.get(this, "_shown")?) {
                    u.send(this, "show", &[Flag(false)])?;
                }
                return Ok(Undefined);
            }
            if !u.equals(u.get(this, "_code")?, Number(0.0)) {
                u.set(this, "_openedByPlayAt", Number(0.0))?;
            }
            was_room = Flag(u.equals(u.get(this, "_view")?, u.text("room")));
            if (u.truth(had)) || (u.truth(was_room)) {
                u.set(this, "_view", u.text("list"))?;
            }
            if (u.truth(u.get(this, "_shown")?))
                && ((((u.truth(had)) || (u.truth(was_room))) || (u.truth(new_code)))
                    || (u.truth(new_queue)))
            {
                u.send(this, "render", &[])?;
            }
        } else if u.equals(kind, u.text("R")) {
            u.send(this, "settle", &[])?;
            u.set(this, "_openedByPlayAt", Number(0.0))?;
            u.set(this, "_queueKey", Number(0.0))?;
            u.set(this, "_queuePlace", Number(0.0))?;
            was = u.get(this, "_room")?;
            u.set(
                this,
                "_room",
                u.record(&[
                    ("key", Number(f64::from(u.int(u.at(head, Number(2.0))?)))),
                    ("level", Number(f64::from(u.int(u.at(head, Number(3.0))?)))),
                    ("max", Number(f64::from(u.int(u.at(head, Number(4.0))?)))),
                    ("size", Number(f64::from(u.int(u.at(head, Number(5.0))?)))),
                    ("wait", Number(f64::from(u.int(u.at(head, Number(6.0))?)))),
                    ("phase", Number(f64::from(u.int(u.at(head, Number(7.0))?)))),
                    ("secs", Number(f64::from(u.int(u.at(head, Number(8.0))?)))),
                    (
                        "owner",
                        Flag(u.equals(u.at(head, Number(9.0))?, u.text("1"))),
                    ),
                    ("pool", Number(f64::from(u.int(u.at(head, Number(10.0))?)))),
                    (
                        "serial",
                        Number(f64::from(u.int(u.at(head, Number(12.0))?))),
                    ),
                    (
                        "kind",
                        u.send(
                            u.class("survarium.rooms.RoomsWire")?,
                            "stateKind",
                            &[u.at(head, Number(13.0))?, rows],
                        )?,
                    ),
                    ("next", Number(f64::from(u.int(u.at(head, Number(14.0))?)))),
                    ("min", Number(f64::from(u.int(u.at(head, Number(15.0))?)))),
                    (
                        "standingBots",
                        Number(f64::from(u.int(u.at(head, Number(17.0))?))),
                    ),
                    (
                        "mixed",
                        Flag(u.compare(u.get(head, "length")?, Number(18.0), Comparison::Greater)),
                    ),
                    (
                        "botCards",
                        Number(f64::from(u.int(u.at(head, Number(18.0))?))),
                    ),
                    ("cards", u.list(&[])),
                    ("members", u.list(&[])),
                    ("last", Number(0.0)),
                    ("lastMode", Number(0.0)),
                    ("switchTo", Null),
                    ("joinIn", Number(-1.0)),
                    ("joinWhy", Number(0.0)),
                    ("teams", Null),
                    ("ownPlayers", Number(0.0)),
                ]),
            )?;
            squads = u.text("");
            u.set(this, "_roomAt", u.builtin(Builtin::Time, &[])?)?;
            if ((was.missing())
                || (!u.equals(u.get(was, "key")?, u.path(this, &["_room", "key"])?)))
                || (!u.equals(u.get(was, "phase")?, Number(3.0)))
            {
                u.set(u.get(this, "roomView")?, "_alerted", Flag(false))?;
            }
            k = Number(f64::from(u.int(Number(1.0))));
            while u.compare(k, u.get(rows, "length")?, Comparison::Less) {
                u.iteration()?;
                r = u.send(
                    u.class("survarium.rooms.RoomsWire")?,
                    "fields",
                    &[u.at(rows, k)?],
                )?;
                if u.equals(u.at(r, Number(0.0))?, u.text("C")) {
                    u.send(
                        u.path(this, &["_room", "cards"])?,
                        "push",
                        &[u.send(u.class("survarium.rooms.RoomsWire")?, "voteCard", &[r])?],
                    )?;
                } else if u.equals(u.at(r, Number(0.0))?, u.text("P")) {
                    u.send(
                        u.path(this, &["_room", "members"])?,
                        "push",
                        &[u.record(&[
                            ("gear", Number(f64::from(u.int(u.at(r, Number(2.0))?)))),
                            ("owner", Flag(u.equals(u.at(r, Number(3.0))?, u.text("1")))),
                            ("me", Flag(u.equals(u.at(r, Number(4.0))?, u.text("1")))),
                            (
                                "inMatch",
                                Flag(u.equals(u.at(r, Number(5.0))?, u.text("1"))),
                            ),
                            ("fit", Number(f64::from(u.int(u.at(r, Number(6.0))?)))),
                            ("away", Flag(u.equals(u.at(r, Number(7.0))?, u.text("1")))),
                            ("squad", Number(0.0)),
                            (
                                "name",
                                u.send(
                                    u.send(r, "slice", &[Number(8.0)])?,
                                    "join",
                                    &[u.text(";")],
                                )?,
                            ),
                        ])],
                    )?;
                } else if u.equals(u.at(r, Number(0.0))?, u.text("J")) {
                    u.set(
                        u.get(this, "_room")?,
                        "joinIn",
                        Number(f64::from(u.int(u.at(r, Number(1.0))?))),
                    )?;
                    u.set(
                        u.get(this, "_room")?,
                        "joinWhy",
                        if u.compare(u.get(r, "length")?, Number(2.0), Comparison::Greater) {
                            Number(f64::from(u.int(u.at(r, Number(2.0))?)))
                        } else {
                            Number(0.0)
                        },
                    )?;
                } else if u.equals(u.at(r, Number(0.0))?, u.text("W")) {
                    u.set(
                        u.get(this, "_room")?,
                        "switchTo",
                        u.record(&[
                            ("key", Number(f64::from(u.int(u.at(r, Number(1.0))?)))),
                            ("max", Number(f64::from(u.int(u.at(r, Number(2.0))?)))),
                            ("players", Number(f64::from(u.int(u.at(r, Number(3.0))?)))),
                            ("size", Number(f64::from(u.int(u.at(r, Number(4.0))?)))),
                            (
                                "name",
                                u.send(
                                    u.send(r, "slice", &[Number(5.0)])?,
                                    "join",
                                    &[u.text(";")],
                                )?,
                            ),
                        ]),
                    )?;
                } else if u.equals(u.at(r, Number(0.0))?, u.text("A")) {
                    u.set(
                        u.get(this, "_room")?,
                        "teams",
                        u.string(u.at(r, Number(1.0))?),
                    )?;
                } else if u.equals(u.at(r, Number(0.0))?, u.text("S")) {
                    squads = u.coerce(u.string(u.at(r, Number(1.0))?), Kind::String);
                } else if u.equals(u.at(r, Number(0.0))?, u.text("L")) {
                    u.set(
                        u.get(this, "_room")?,
                        "last",
                        Number(f64::from(u.int(u.at(r, Number(1.0))?))),
                    )?;
                    u.set(
                        u.get(this, "_room")?,
                        "lastMode",
                        if u.compare(u.get(r, "length")?, Number(2.0), Comparison::Greater) {
                            Number(f64::from(u.int(u.at(r, Number(2.0))?)))
                        } else {
                            Number(0.0)
                        },
                    )?;
                } else if u.equals(u.at(r, Number(0.0))?, u.text("Z")) {
                    u.set(
                        u.get(this, "_room")?,
                        "ownPlayers",
                        Number(f64::from(u.int(u.at(r, Number(1.0))?))),
                    )?;
                }
                k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
            }
            u.send(
                u.class("survarium.rooms.RoomsLook")?,
                "markSquads",
                &[u.path(this, &["_room", "members"])?, squads],
            )?;
            u.set(
                u.class("survarium.gsearch.LobbyGameLoad")?,
                "twist",
                if u.equals(u.path(this, &["_room", "phase"])?, Number(2.0)) {
                    u.path(this, &["_room", "lastMode"])?
                } else {
                    Number(0.0)
                },
            )?;
            said = Number(f64::from(u.int(
                if u.compare(u.get(head, "length")?, Number(16.0), Comparison::Greater) {
                    Number(f64::from(u.int(u.at(head, Number(16.0))?)))
                } else {
                    Number(0.0)
                },
            )));
            if ((u.compare(said, Number(0.0), Comparison::Greater)) && (!was.missing()))
                && (u.equals(u.get(was, "key")?, u.path(this, &["_room", "key"])?))
            {
                u.send(u.get(this, "createView")?, "notMade", &[])?;
            }
            code_changed = Flag(u.truth(u.send(
                this,
                "codeTold",
                &[said, rows, {
                    let test = Flag(!was.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(was, "key")?, u.path(this, &["_room", "key"])?))
                    }
                }],
            )?));
            u.send(this, "applyPlay", &[])?;
            parts = u.list(&[]);
            q = Number(0.0);
            while u.compare(q, u.get(rows, "length")?, Comparison::Less) {
                u.iteration()?;
                u.send(
                    parts,
                    "push",
                    &[u.string(u.get(u.at(rows, q)?, "nickname")?)],
                )?;
                q = Number(f64::from(u.int(Number((u.number(q)) + 1.0))));
            }
            u.put(head, Number(8.0), u.text(""))?;
            u.put(parts, Number(0.0), u.send(head, "join", &[u.text(";")])?)?;
            sig = u.coerce(u.send(parts, "join", &[u.text("|")])?, Kind::String);
            changed = Flag(!u.equals(sig, u.get(this, "_roomSig")?));
            u.set(this, "_roomSig", sig)?;
            if (was.missing()) || (!u.equals(u.get(was, "key")?, u.path(this, &["_room", "key"])?))
            {
                if u.truth(u.path(this, &["_room", "owner"])?) {
                    u.send(u.get(this, "createView")?, "made", &[])?;
                }
                u.set(this, "_view", u.text("room"))?;
                if !(u.truth(u.get(this, "_shown")?)) {
                    u.send(this, "show", &[Flag(true)])?;
                }
            }
            if (u.truth(u.get(this, "_shown")?))
                && (((u.equals(u.get(this, "_view")?, u.text("room"))) && (u.truth(changed)))
                    || ((!u.equals(u.get(this, "_view")?, u.text("room")))
                        && (u.truth(code_changed))))
            {
                u.send(this, "render", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn level_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let level = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            if u.equals(level, Number(0.0)) {
                u.send(this, "say", &[u.text("st_srp_rooms_any")])?
            } else {
                u.string(u.send(u.class("survarium.Util")?, "equipmentLevel", &[level])?)
            },
            Kind::String,
        ))
    }

    fn phase_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        if u.equals(u.get(room, "phase")?, Number(3.0)) {
            return Ok(u.coerce(
                u.add(&[
                    u.send(this, "say", &[u.text("st_srp_rooms_voting")])?,
                    u.text(" "),
                    u.send(
                        u.class("survarium.rooms.RoomsText")?,
                        "clock",
                        &[u.get(room, "secs")?],
                    )?,
                ]),
                Kind::String,
            ));
        }
        if u.equals(u.get(room, "phase")?, Number(1.0)) {
            return Ok(u.coerce(
                u.add(&[
                    u.send(this, "say", &[u.text("st_srp_rooms_countdown")])?,
                    u.text(" "),
                    u.send(
                        u.class("survarium.rooms.RoomsText")?,
                        "clock",
                        &[u.get(room, "secs")?],
                    )?,
                ]),
                Kind::String,
            ));
        }
        if u.equals(u.get(room, "phase")?, Number(2.0)) {
            return Ok(u.coerce(
                u.add(&[
                    u.send(this, "say", &[u.text("st_srp_rooms_in_match")])?,
                    u.text(" "),
                    u.send(
                        u.class("survarium.rooms.RoomsText")?,
                        "clock",
                        &[u.get(room, "secs")?],
                    )?,
                ]),
                Kind::String,
            ));
        }
        Ok(u.coerce(
            u.send(this, "say", &[u.text("st_srp_rooms_waiting_short")])?,
            Kind::String,
        ))
    }

    fn entry(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut list: Value;
        let mut i: Value;
        {
            let iteration_values = u.list(&[u.get(this, "_pool")?, u.get(this, "_onlyShown")?]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                list = u.at(iteration_values, key_of)?;
                i = Number(0.0);
                while u.compare(i, u.get(list, "length")?, Comparison::Less) {
                    u.iteration()?;
                    if u.equals(u.get(u.at(list, i)?, "map")?, id) {
                        return u.at(list, i);
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
        }
        Ok(Null)
    }

    fn ask_members(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Flag(u.truth(Value::arg(args, 0)));

        let room = if u.equals(u.get(this, "_view")?, u.text("room")) {
            u.get(this, "_room")?
        } else {
            u.send(u.get(this, "listView")?, "chosenRoom", &[])?
        };
        if room.missing() {
            return Ok(Undefined);
        }
        let t = Number(f64::from(u.int(u.builtin(Builtin::Time, &[])?)));
        if ((!(u.truth(now))) && (u.equals(u.get(room, "key")?, u.get(this, "_membersKey")?)))
            && (u.compare(
                Number((u.number(t)) - (u.number(u.get(this, "_membersAt")?))),
                Number(3000.0),
                Comparison::Less,
            ))
        {
            return Ok(Undefined);
        }
        u.set(this, "_membersKey", u.get(room, "key")?)?;
        u.set(this, "_membersAt", t)?;
        u.send(
            u.class("survarium.rooms.RoomsWire")?,
            "send",
            &[
                u.plus(
                    u.get(u.class("survarium.rooms.RoomsWire")?, "MEMBERS")?,
                    u.get(room, "key")?,
                ),
                Number(1.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn take_members(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let head = Value::arg(args, 0);
        let rows = Value::arg(args, 1);

        let mut f: Value;
        let mut name: Value;
        let key = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(head, Number(2.0))?)))),
        ));
        if !u.equals(key, u.get(this, "_membersKey")?) {
            return Ok(Undefined);
        }
        let list = u.list(&[]);
        let mut sig = u.text("");
        let mut i = Number(f64::from(u.int(Number(1.0))));
        while u.compare(
            u.plus(i, Number(1.0)),
            u.get(rows, "length")?,
            Comparison::Less,
        ) {
            u.iteration()?;
            f = u.send(
                u.class("survarium.rooms.RoomsWire")?,
                "fields",
                &[u.at(rows, i)?],
            )?;
            if ((!u.equals(u.at(f, Number(0.0))?, u.text("P")))
                || (u.compare(u.get(f, "length")?, Number(10.0), Comparison::Less)))
                || (u.at(rows, u.plus(i, Number(1.0)))?.missing())
            {
                i = Number(f64::from(u.int(u.plus(i, Number(2.0)))));
                continue;
            }
            name = u.coerce(
                u.string(u.get(u.at(rows, u.plus(i, Number(1.0)))?, "nickname")?),
                Kind::String,
            );
            sig = u.coerce(
                u.plus(
                    sig,
                    u.add(&[
                        u.string(u.get(u.at(rows, i)?, "nickname")?),
                        u.text("|"),
                        name,
                        u.text("|"),
                    ]),
                ),
                Kind::String,
            );
            u.send(
                list,
                "push",
                &[u.record(&[
                    ("gear", Number(f64::from(u.int(u.at(f, Number(2.0))?)))),
                    ("owner", Flag(u.equals(u.at(f, Number(3.0))?, u.text("1")))),
                    ("me", Flag(u.equals(u.at(f, Number(4.0))?, u.text("1")))),
                    (
                        "inMatch",
                        Flag(u.equals(u.at(f, Number(5.0))?, u.text("1"))),
                    ),
                    ("fit", Number(f64::from(u.int(u.at(f, Number(6.0))?)))),
                    ("away", Flag(u.equals(u.at(f, Number(7.0))?, u.text("1")))),
                    (
                        "account",
                        Number(f64::from(u.int(u.at(f, Number(9.0))?) as u32)),
                    ),
                    (
                        "squad",
                        if u.compare(u.get(f, "length")?, Number(10.0), Comparison::Greater) {
                            Number(f64::from(u.int(u.at(f, Number(10.0))?)))
                        } else {
                            Number(0.0)
                        },
                    ),
                    ("name", name),
                ])],
            )?;
            i = Number(f64::from(u.int(u.plus(i, Number(2.0)))));
        }
        if ((!u.get(this, "_seen")?.missing()) && (u.equals(u.path(this, &["_seen", "key"])?, key)))
            && (u.equals(u.path(this, &["_seen", "sig"])?, sig))
        {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_seen",
            u.record(&[("key", key), ("sig", sig), ("members", list)]),
        )?;
        u.send(u.get(this, "listView")?, "drawMembers", &[])?;
        Ok(Undefined)
    }

    fn release_input_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((!u.get(this, "stage")?.missing()) && (!u.path(this, &["stage", "focus"])?.missing()))
            && (u.truth(u.send(this, "contains", &[u.path(this, &["stage", "focus"])?])?))
        {
            u.set(u.get(this, "stage")?, "focus", Null)?;
        }
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "releaseInputFocus", &[])?;

        while u.compare(
            u.path(this, &["look", "_content", "numChildren"])?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(
                u.path(this, &["look", "_content"])?,
                "removeChildAt",
                &[Number(0.0)],
            )?;
        }

        while u.compare(
            u.path(this, &["look", "_backdrop", "numChildren"])?,
            Number(0.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(
                u.path(this, &["look", "_backdrop"])?,
                "removeChildAt",
                &[Number(0.0)],
            )?;
        }
        u.send(u.path(this, &["look", "presses"])?, "clear", &[])?;
        u.set(u.get(this, "listView")?, "_stateCells", u.record(&[]))?;
        u.set(u.get(this, "listView")?, "_listHits", u.list(&[]))?;
        u.set(u.get(this, "roomView")?, "_roomHits", u.list(&[]))?;
        u.set(u.get(this, "listView")?, "_joinPin", Null)?;
        if !u.path(this, &["createView", "_makePin"])?.missing() {
            u.set(
                u.get(this, "createView")?,
                "_makePinText",
                u.path(this, &["createView", "_makePin", "text"])?,
            )?;
        }
        u.set(u.get(this, "createView")?, "_makePin", Null)?;
        Ok(Undefined)
    }

    fn render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_shown")?)) {
            return Ok(Undefined);
        }
        let focused = if !u.get(this, "stage")?.missing() {
            u.cast(u.path(this, &["stage", "focus"])?, u.class("TextField")?)
        } else {
            Null
        };
        let editing_pin = Flag(u.truth({
            let test = Flag(!focused.missing());
            if !u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.equals(focused, u.path(this, &["listView", "_joinPin"])?));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(focused, u.path(this, &["createView", "_makePin"])?))
                    }
                }
            }
        }));
        let selection_start = Number(f64::from(u.int(if u.truth(editing_pin) {
            u.get(focused, "selectionBeginIndex")?
        } else {
            Number(0.0)
        })));
        let selection_end = Number(f64::from(u.int(if u.truth(editing_pin) {
            u.get(focused, "selectionEndIndex")?
        } else {
            Number(0.0)
        })));
        if !u.path(this, &["listView", "_joinPin"])?.missing() {
            u.set(
                u.get(this, "listView")?,
                "_pinText",
                u.path(this, &["listView", "_joinPin", "text"])?,
            )?;
        }
        u.send(this, "clear", &[])?;
        let title = u.coerce(
            if (u.equals(u.get(this, "_view")?, u.text("room")))
                && (!u.get(this, "_room")?.missing())
            {
                u.add(&[
                    u.send(this, "say", &[u.text("st_srp_rooms_room")])?,
                    u.text(" "),
                    u.path(this, &["_room", "key"])?,
                ])
            } else {
                if u.equals(u.get(this, "_view")?, u.text("create")) {
                    u.send(this, "say", &[u.text("st_srp_rooms_new")])?
                } else {
                    u.send(this, "say", &[u.text("st_srp_rooms_servers")])?
                }
            },
            Kind::String,
        );
        u.set(u.get(this, "look")?, "_scrollInner", Null)?;
        u.set(u.get(this, "look")?, "_scrollThumb", Null)?;
        let body = u.construct(u.class("Shape")?, &[])?;
        let bg = u.get(body, "graphics")?;
        u.send(bg, "beginFill", &[Number(3817028.0), Number(1.0)])?;
        u.send(
            bg,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.path(this, &["look", "_w"])?,
                u.path(this, &["look", "_h"])?,
            ],
        )?;
        u.send(bg, "endFill", &[])?;
        u.send(bg, "beginFill", &[Number(1250583.0), Number(0.97)])?;
        u.send(
            bg,
            "drawRect",
            &[
                Number(1.0),
                Number(1.0),
                Number((u.number(u.path(this, &["look", "_w"])?)) - (2.0)),
                Number((u.number(u.path(this, &["look", "_h"])?)) - (2.0)),
            ],
        )?;
        u.send(bg, "endFill", &[])?;
        let m = u.construct(u.class("Matrix")?, &[])?;
        u.send(
            m,
            "createGradientBox",
            &[
                u.path(this, &["look", "_w"])?,
                Number(38.0),
                Number((u.number(u.get(u.class("Math")?, "PI")?)) / (2.0)),
                Number(0.0),
                Number(0.0),
            ],
        )?;
        u.send(
            bg,
            "beginGradientFill",
            &[
                u.text("linear"),
                u.list(&[Number(987412.0), Number(724240.0)]),
                u.list(&[Number(1.0), Number(1.0)]),
                u.list(&[Number(0.0), Number(255.0)]),
                m,
            ],
        )?;
        u.send(
            bg,
            "drawRect",
            &[
                Number(1.0),
                Number(1.0),
                Number((u.number(u.path(this, &["look", "_w"])?)) - (2.0)),
                Number(38.0),
            ],
        )?;
        u.send(bg, "endFill", &[])?;
        u.send(bg, "beginFill", &[Number(263431.0), Number(1.0)])?;
        u.send(
            bg,
            "drawRect",
            &[
                Number(1.0),
                u.plus(Number(38.0), Number(1.0)),
                Number((u.number(u.path(this, &["look", "_w"])?)) - (2.0)),
                Number(3.0),
            ],
        )?;
        u.send(bg, "endFill", &[])?;
        u.send(u.path(this, &["look", "_backdrop"])?, "addChild", &[body])?;
        if !u.get(this, "_room")?.missing() {
            u.send(this, "drawTabs", &[])?;
        } else {
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    u.path(this, &["look", "_content"])?,
                    title,
                    Number(0.0),
                    u.plus(Number(1.0), Number((38.0) / (2.0))),
                    u.path(this, &["look", "_w"])?,
                    Number(15.0),
                    Number(14014682.0),
                    u.text("center"),
                ],
            )?;
        }
        u.send(
            u.get(this, "look")?,
            "closeButton",
            &[u.get(this, "onHide")?],
        )?;
        if (u.equals(u.get(this, "_view")?, u.text("room"))) && (!u.get(this, "_room")?.missing()) {
            u.send(u.get(this, "roomView")?, "render", &[])?;
        } else if u.equals(u.get(this, "_view")?, u.text("create")) {
            u.send(u.get(this, "createView")?, "render", &[])?;
        } else {
            u.send(u.get(this, "listView")?, "render", &[])?;
        }
        if !u.get(this, "_offer")?.missing() {
            u.send(this, "drawOffer", &[])?;
        }
        let pin = if u.equals(u.get(this, "_view")?, u.text("create")) {
            u.path(this, &["createView", "_makePin"])?
        } else {
            u.path(this, &["listView", "_joinPin"])?
        };
        if (((u.truth(editing_pin)) && (!pin.missing())) && (u.get(this, "_offer")?.missing()))
            && (!u.get(this, "stage")?.missing())
        {
            u.set(u.get(this, "stage")?, "focus", pin)?;
            u.send(pin, "setSelection", &[selection_start, selection_end])?;
        }
        Ok(Undefined)
    }

    fn draw_tabs(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut on: Value;
        let mut tab: Value;
        let tab_w = Number(160.0);
        let x = Number(f64::from(u.int(Number(
            ((u.number(u.path(this, &["look", "_w"])?)) - ((2.0) * (u.number(tab_w)))) / (2.0),
        ))));
        let tabs = u.list(&[
            u.list(&[
                u.text("myRoom"),
                u.text("st_srp_rooms_my_room"),
                Flag(u.equals(u.get(this, "_view")?, u.text("room"))),
            ]),
            u.list(&[
                u.text("allRooms"),
                u.text("st_srp_rooms_all_rooms"),
                Flag(!u.equals(u.get(this, "_view")?, u.text("room"))),
            ]),
        ]);
        let mut i = Number(0.0);
        while u.compare(i, u.get(tabs, "length")?, Comparison::Less) {
            u.iteration()?;
            on = Flag(u.truth(u.at(u.at(tabs, i)?, Number(2.0))?));
            tab = u.construct(u.class("Sprite")?, &[])?;
            u.set(
                tab,
                "x",
                u.plus(x, Number((u.number(i)) * (u.number(tab_w)))),
            )?;
            u.set(tab, "y", Number(1.0))?;
            u.send(
                u.get(tab, "graphics")?,
                "beginFill",
                &[
                    if u.truth(on) {
                        Number(3943440.0)
                    } else {
                        Number(0.0)
                    },
                    if u.truth(on) {
                        Number(0.6)
                    } else {
                        Number(0.01)
                    },
                ],
            )?;
            u.send(
                u.get(tab, "graphics")?,
                "drawRect",
                &[Number(0.0), Number(0.0), tab_w, Number(38.0)],
            )?;
            u.send(u.get(tab, "graphics")?, "endFill", &[])?;
            if u.truth(on) {
                u.send(
                    u.get(tab, "graphics")?,
                    "beginFill",
                    &[Number(14722638.0), Number(1.0)],
                )?;
                u.send(
                    u.get(tab, "graphics")?,
                    "drawRect",
                    &[Number(0.0), Number((38.0) - (3.0)), tab_w, Number(3.0)],
                )?;
                u.send(u.get(tab, "graphics")?, "endFill", &[])?;
            }
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    tab,
                    u.send(this, "say", &[u.at(u.at(tabs, i)?, Number(1.0))?])?,
                    Number(0.0),
                    Number((38.0) / (2.0)),
                    tab_w,
                    Number(15.0),
                    if u.truth(on) {
                        Number(16777215.0)
                    } else {
                        Number(9675695.0)
                    },
                    u.text("center"),
                ],
            )?;
            u.set(tab, "name", u.at(u.at(tabs, i)?, Number(0.0))?)?;
            u.send(
                u.path(this, &["look", "presses"])?,
                "add",
                &[tab, u.get(this, "onTab")?],
            )?;
            u.send(u.path(this, &["look", "_content"])?, "addChild", &[tab])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn on_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab = Value::arg(args, 0);

        let view = u.coerce(
            if u.equals(u.get(tab, "name")?, u.text("myRoom")) {
                u.text("room")
            } else {
                u.text("list")
            },
            Kind::String,
        );
        if (u.get(this, "_room")?.missing()) || (u.equals(view, u.get(this, "_view")?)) {
            return Ok(Undefined);
        }
        u.send(u.class("survarium.rooms.RoomsLook")?, "clickSound", &[])?;
        u.set(this, "_view", view)?;
        u.set(this, "_code", Number(0.0))?;
        u.set(u.get(this, "look")?, "_scrollPx", Number(0.0))?;
        if u.equals(view, u.text("list")) {
            u.send(this, "askList", &[])?;
        }
        u.send(this, "render", &[])?;
        u.send(this, "askMembers", &[Flag(true)])?;
        Ok(Undefined)
    }

    fn ask_offer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let room = Value::arg(args, 0);
        u.set(this, "_offer", Null)?;
        u.set(
            this,
            "_offerAsk",
            u.record(&[
                ("room", room),
                ("play", Flag(false)),
                ("at", u.builtin(Builtin::Time, &[])?),
            ]),
        )?;
        u.send(
            this,
            "ask",
            &[
                u.plus(
                    u.get(u.class("survarium.rooms.RoomsWire")?, "OFFER")?,
                    Number(f64::from(u.int(u.get(room, "key")?))),
                ),
                Number(1.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn take_offer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let head = Value::arg(args, 0);

        let asked = u.get(this, "_offerAsk")?;
        if asked.missing() {
            return Ok(Undefined);
        }
        u.set(this, "_offerAsk", Null)?;
        let kind = Number(f64::from(
            u.int(Number(f64::from(u.int(u.at(head, Number(3.0))?)))),
        ));
        if (((!u.equals(kind, Number(1.0))) && (!u.equals(kind, Number(2.0))))
            && (!u.equals(kind, Number(3.0))))
            && (!u.equals(kind, Number(4.0)))
        {
            u.send(this, "goOn", &[asked, Number(0.0)])?;
            return Ok(Undefined);
        }
        let full = Flag(u.truth({
            let test = Flag(!u.get(asked, "room")?.missing());
            if !u.truth(test) {
                test
            } else {
                {
                    let test = u.path(asked, &["room", "rosterFull"])?;
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            u.path(asked, &["room", "players"])?,
                            Number((u.number(u.path(asked, &["room", "size"])?)) * (2.0)),
                            Comparison::GreaterEqual,
                        ))
                    }
                }
            }
        }));
        let alternate = Flag(u.truth({
            let test = u.get(asked, "play")?;
            if !u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.equals(u.at(head, Number(8.0))?, u.text("2")));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.at(head, Number(8.0))?, u.text("3")))
                    }
                }
            }
        }));
        u.set(
            this,
            "_offer",
            u.record(&[
                (
                    "target",
                    if u.truth(alternate) {
                        Number(f64::from(u.int(u.at(head, Number(2.0))?)))
                    } else {
                        Number(0.0)
                    },
                ),
                (
                    "players",
                    Number(f64::from(u.int(u.at(head, Number(9.0))?))),
                ),
                ("waitForSeat", {
                    let test = alternate;
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.at(head, Number(8.0))?, u.text("3")))
                    }
                }),
                ("kind", kind),
                ("preset", Number(f64::from(u.int(u.at(head, Number(4.0))?)))),
                ("level", Number(f64::from(u.int(u.at(head, Number(5.0))?)))),
                ("gear", Number(f64::from(u.int(u.at(head, Number(6.0))?)))),
                ("max", Number(f64::from(u.int(u.at(head, Number(7.0))?)))),
                ("room", u.get(asked, "room")?),
                ("play", u.get(asked, "play")?),
                ("queue", {
                    let test = {
                        let test = {
                            let test = u.get(asked, "play")?;
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(u.compare(
                                    u.get(head, "length")?,
                                    Number(8.0),
                                    Comparison::Greater,
                                ))
                            }
                        };
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(u.at(head, Number(8.0))?, u.text("1")))
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        {
                            let test = full;
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(u.equals(kind, Number(1.0)))
                            }
                        }
                    }
                }),
            ]),
        )?;
        u.set(this, "_busyAt", Number(0.0))?;
        u.set(this, "_playAskedAt", Number(0.0))?;
        u.send(this, "applyPlay", &[])?;
        if !(u.truth(u.get(this, "_shown")?)) {
            u.send(this, "show", &[Flag(true)])?;
        } else {
            u.send(this, "render", &[])?;
        }
        u.send(this, "enterOfferModal", &[])?;
        Ok(Undefined)
    }

    fn go_on(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let asked = Value::arg(args, 0);
        let preset = Number(f64::from(u.int(Value::arg(args, 1))));
        if !(u.truth(u.get(asked, "play")?)) {
            u.send(
                u.get(this, "listView")?,
                "joinWith",
                &[u.get(asked, "room")?, preset],
            )?;
            return Ok(Undefined);
        }
        u.set(
            this,
            "_fastUntil",
            u.plus(u.builtin(Builtin::Time, &[])?, Number(10000.0)),
        )?;
        u.set(this, "_playAskedAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(this, "applyPlay", &[])?;
        u.send(
            this,
            "ask",
            &[
                if u.compare(preset, Number(0.0), Comparison::Greater) {
                    u.add(&[
                        u.get(u.class("survarium.rooms.RoomsWire")?, "PRESET")?,
                        Number(((u.number(preset)) - (1.0)) * (100000.0)),
                        Number(f64::from(u.int(u.get(asked, "target")?))),
                    ])
                } else {
                    u.get(u.class("survarium.rooms.RoomsWire")?, "PLAY")?
                },
                Number(1.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn draw_offer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let players: Value;
        let mut choice0: Value;

        u.send(u.path(this, &["look", "presses"])?, "clear", &[])?;
        let cover = u.construct(u.class("Sprite")?, &[])?;
        u.send(
            u.get(cover, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(0.6)],
        )?;
        u.send(
            u.get(cover, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.path(this, &["look", "_w"])?,
                u.path(this, &["look", "_h"])?,
            ],
        )?;
        u.send(u.get(cover, "graphics")?, "endFill", &[])?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[cover])?;
        let w = Number(560.0);
        let h = Number(u.number(if u.truth(u.path(this, &["_offer", "target"])?) {
            Number(178.0)
        } else {
            Number(150.0)
        }));
        let x = Number(f64::from(u.int(Number(
            ((u.number(u.path(this, &["look", "_w"])?)) - (u.number(w))) / (2.0),
        ))));
        let y = Number(f64::from(u.int(Number(
            ((u.number(u.path(this, &["look", "_h"])?)) - (u.number(h))) / (2.0),
        ))));
        let box_ = u.construct(u.class("Shape")?, &[])?;
        u.send(
            u.get(box_, "graphics")?,
            "beginFill",
            &[Number(3817028.0), Number(1.0)],
        )?;
        u.send(u.get(box_, "graphics")?, "drawRect", &[x, y, w, h])?;
        u.send(u.get(box_, "graphics")?, "endFill", &[])?;
        u.send(
            u.get(box_, "graphics")?,
            "beginFill",
            &[Number(1250583.0), Number(1.0)],
        )?;
        u.send(
            u.get(box_, "graphics")?,
            "drawRect",
            &[
                u.plus(x, Number(1.0)),
                u.plus(y, Number(1.0)),
                Number((u.number(w)) - (2.0)),
                Number((u.number(h)) - (2.0)),
            ],
        )?;
        u.send(u.get(box_, "graphics")?, "endFill", &[])?;
        u.send(u.path(this, &["look", "_content"])?, "addChild", &[box_])?;
        let text = u.coerce(
            if u.equals(u.path(this, &["_offer", "kind"])?, Number(4.0)) {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[
                        u.text("st_srp_rooms_offer_manual"),
                        u.send(
                            u.class("survarium.Util")?,
                            "equipmentLevel",
                            &[u.path(this, &["_offer", "max"])?],
                        )?,
                        u.send(
                            u.class("survarium.Util")?,
                            "equipmentLevel",
                            &[u.path(this, &["_offer", "gear"])?],
                        )?,
                    ],
                )?
            } else {
                if u.equals(u.path(this, &["_offer", "kind"])?, Number(3.0)) {
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[
                            u.text("st_srp_rooms_offer_unfit"),
                            u.send(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                "loadoutName",
                                &[u.path(this, &["_offer", "preset"])?],
                            )?,
                            u.send(
                                u.class("survarium.Util")?,
                                "equipmentLevel",
                                &[u.path(this, &["_offer", "level"])?],
                            )?,
                        ],
                    )?
                } else {
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[
                            if u.equals(u.path(this, &["_offer", "kind"])?, Number(1.0)) {
                                u.text("st_srp_rooms_offer_higher")
                            } else {
                                u.text("st_srp_rooms_offer_fits")
                            },
                            u.send(
                                u.class("survarium.Util")?,
                                "equipmentLevel",
                                &[u.path(this, &["_offer", "max"])?],
                            )?,
                            u.send(
                                u.class("survarium.Util")?,
                                "equipmentLevel",
                                &[u.path(this, &["_offer", "gear"])?],
                            )?,
                            u.send(
                                u.class("survarium.player.LocalPlayerProfile")?,
                                "loadoutName",
                                &[u.path(this, &["_offer", "preset"])?],
                            )?,
                            u.send(
                                u.class("survarium.Util")?,
                                "equipmentLevel",
                                &[u.path(this, &["_offer", "level"])?],
                            )?,
                        ],
                    )?
                }
            },
            Kind::String,
        );
        let tf = u.send(
            u.get(this, "look")?,
            "text",
            &[
                u.path(this, &["look", "_content"])?,
                u.text(""),
                u.plus(x, Number(20.0)),
                u.plus(y, Number(18.0)),
                Number((u.number(w)) - (40.0)),
                Number(15.0),
                Number(15265522.0),
                u.text("center"),
            ],
        )?;
        u.set(tf, "multiline", Flag(true))?;
        u.set(tf, "wordWrap", Flag(true))?;
        u.set(tf, "height", Number(48.0))?;
        u.set(tf, "text", text)?;
        if u.truth(u.path(this, &["_offer", "target"])?) {
            players = u.coerce(
                u.send(this, "say", &[u.text("st_srp_rooms_players")])?,
                Kind::String,
            );
            choice0 = u.coerce(
                u.add(&[
                    u.send(this, "say", &[u.text("st_srp_rooms_level")])?,
                    u.text(" "),
                    u.send(
                        u.class("survarium.Util")?,
                        "equipmentLevel",
                        &[u.path(this, &["_offer", "max"])?],
                    )?,
                    u.text("  ·  "),
                    players,
                    u.text(" "),
                    u.path(this, &["_offer", "players"])?,
                ]),
                Kind::String,
            );
            if u.truth(u.path(this, &["_offer", "waitForSeat"])?) {
                choice0 = u.coerce(
                    u.plus(
                        choice0,
                        u.plus(
                            u.text("  ·  "),
                            u.send(this, "say", &[u.text("st_srp_rooms_queue")])?,
                        ),
                    ),
                    Kind::String,
                );
            }
            u.send(
                u.get(this, "look")?,
                "rowText",
                &[
                    u.path(this, &["look", "_content"])?,
                    choice0,
                    u.plus(x, Number(20.0)),
                    u.plus(y, Number(92.0)),
                    Number((u.number(w)) - (40.0)),
                    Number(16.0),
                    Number(14722638.0),
                    u.text("center"),
                    Number(12.0),
                ],
            )?;
        }
        let bw = Number(u.number(if u.truth(u.path(this, &["_offer", "target"])?) {
            Number(250.0)
        } else {
            Number(200.0)
        }));
        let by = Number((u.number(u.plus(y, h))) - (50.0));
        let as_is = Flag(u.truth({
            let test = {
                let test = u.path(this, &["_offer", "target"])?;
                if u.truth(test) {
                    test
                } else {
                    u.path(this, &["_offer", "queue"])?
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.path(this, &["_offer", "kind"])?, Number(1.0)))
            }
        }));
        let first = u.coerce(
            if u.truth(u.path(this, &["_offer", "target"])?) {
                u.text("st_srp_rooms_enter_empty")
            } else {
                if u.truth(u.path(this, &["_offer", "queue"])?) {
                    u.text("st_srp_rooms_queue")
                } else {
                    if u.equals(u.path(this, &["_offer", "kind"])?, Number(1.0)) {
                        u.text("st_srp_rooms_enter_anyway")
                    } else {
                        u.text("st_srp_rooms_exit")
                    }
                }
            },
            Kind::String,
        );
        u.send(
            u.get(this, "look")?,
            "button",
            &[
                u.path(this, &["look", "_content"])?,
                u.send(this, "say", &[first])?,
                Number(
                    ((u.number(u.plus(x, Number((u.number(w)) / (2.0))))) - (u.number(bw))) - (8.0),
                ),
                by,
                bw,
                if u.truth(as_is) {
                    u.get(this, "onOfferAsIs")?
                } else {
                    u.get(this, "onOfferExit")?
                },
                Null,
                Number(32.0),
            ],
        )?;
        let accept = u.coerce(
            u.send(
                this,
                "say",
                &[
                    if u.equals(u.path(this, &["_offer", "kind"])?, Number(4.0)) {
                        u.text("st_srp_lobby_title")
                    } else {
                        if u.truth(u.path(this, &["_offer", "waitForSeat"])?) {
                            u.text("st_srp_rooms_switch_queue")
                        } else {
                            u.text("st_srp_rooms_switch_enter")
                        }
                    },
                ],
            )?,
            Kind::String,
        );
        u.send(
            u.get(this, "look")?,
            "button",
            &[
                u.path(this, &["look", "_content"])?,
                accept,
                u.add(&[x, Number((u.number(w)) / (2.0)), Number(8.0)]),
                by,
                bw,
                u.get(this, "onOfferSwitch")?,
                Null,
                Number(32.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_offer_as_is(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let offer = u.get(this, "_offer")?;
        u.set(this, "_offer", Null)?;
        if !offer.missing() {
            u.send(this, "goOn", &[offer, Number(0.0)])?;
        }
        u.send(this, "render", &[])?;
        Ok(Undefined)
    }

    fn on_offer_switch(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let offer = u.get(this, "_offer")?;
        u.set(this, "_offer", Null)?;
        if (!offer.missing()) && (u.equals(u.get(offer, "kind")?, Number(4.0))) {
            u.send(this, "show", &[Flag(false)])?;
            return Ok(Undefined);
        }
        if !offer.missing() {
            u.send(
                this,
                "goOn",
                &[offer, Number(f64::from(u.int(u.get(offer, "preset")?)))],
            )?;
        }
        u.send(this, "render", &[])?;
        Ok(Undefined)
    }

    fn on_offer_exit(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_offer", Null)?;
        u.send(this, "render", &[])?;
        Ok(Undefined)
    }

    fn bot_sizes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut entry: Value;
        {
            let iteration_values = u.get(this, "_pool")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                entry = u.at(iteration_values, key_of)?;
                if u.truth(u.get(entry, "bots")?) {
                    return u.get(this, "_botSizes");
                }
            }
        }
        Ok(u.list(&[]))
    }

    fn bot_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            if u.compare(
                u.get(u.send(this, "botSizes", &[])?, "length")?,
                Number(0.0),
                Comparison::Greater,
            ) {
                u.get(this, "_botSize")?
            } else {
                Number(0.0)
            },
        ))))
    }

    fn code_told(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let code = Number(f64::from(u.int(Value::arg(args, 0))));
        let rows = Value::arg(args, 1);
        let same = Flag(u.truth(Value::arg(args, 2)));

        let mut row: Value;
        let mut r: Value;

        if ((u.equals(code, Number(0.0))) && (u.truth(same)))
            && ((u.compare(u.get(this, "_code")?, Number(0.0), Comparison::Less))
                || (u.compare(
                    Number(
                        (u.number(u.builtin(Builtin::Time, &[])?))
                            - (u.number(u.get(this, "_codeAt")?)),
                    ),
                    u.get(u.class("survarium.rooms.RoomsWindow")?, "CODE_MS")?,
                    Comparison::Less,
                )))
        {
            return Ok(Flag(false));
        }
        let mut numbers = u.list(&[]);
        {
            let iteration_values = rows;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                r = u.send(u.class("survarium.rooms.RoomsWire")?, "fields", &[row])?;
                if u.equals(u.at(r, Number(0.0))?, u.text("X")) {
                    numbers = u.list(&[
                        Number(f64::from(u.int(u.at(r, Number(1.0))?))),
                        Number(f64::from(u.int(u.at(r, Number(2.0))?))),
                    ]);
                }
            }
        }
        let changed = Flag(u.truth({
            let test = Flag(!u.equals(code, u.get(this, "_code")?));
            if u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.send(numbers, "join", &[])?,
                    u.send(u.get(this, "_codeNumbers")?, "join", &[])?,
                ))
            }
        }));
        u.set(this, "_code", code)?;
        u.set(this, "_codeNumbers", numbers)?;
        u.set(this, "_codeAt", u.builtin(Builtin::Time, &[])?)?;
        Ok(Flag(u.truth(changed)))
    }

    fn refusal(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.equals(u.get(this, "_code")?, Number(0.0)))
            || (u.equals(u.get(this, "_code")?, Number(15.0)))
        {
            return Ok(u.text(""));
        }
        Ok(u.coerce(
            if u.compare(u.get(this, "_code")?, Number(0.0), Comparison::Less) {
                u.send(this, "say", &[u.text("st_srp_rooms_pin_4_digits")])?
            } else {
                u.send(
                    u.class("survarium.rooms.RoomsText")?,
                    "codeText",
                    &[
                        u.get(this, "_code")?,
                        u.at(u.get(this, "_codeNumbers")?, Number(0.0))?,
                        u.at(u.get(this, "_codeNumbers")?, Number(1.0))?,
                    ],
                )?
            },
            Kind::String,
        ))
    }

    fn tab_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((u.get(this, "_room")?.missing())
            && (!u.equals(u.get(this, "_queueKey")?, Number(0.0))))
            && (!(u.truth(u.get(this, "_shown")?)))
        {
            u.send(
                this,
                "setTab",
                &[u.add(&[
                    u.send(this, "say", &[u.text("st_srp_rooms_queue")])?,
                    u.text(" "),
                    u.get(this, "_queuePlace")?,
                ])],
            )?;
            return Ok(Undefined);
        }
        if (u.get(this, "_room")?.missing()) || (u.truth(u.get(this, "_shown")?)) {
            u.send(
                this,
                "setTab",
                &[u.send(this, "say", &[u.text("st_srp_rooms_servers")])?],
            )?;
            return Ok(Undefined);
        }
        let left = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["_room", "secs"])?))
                - (f64::from(u.int(Number(
                    ((u.number(u.builtin(Builtin::Time, &[])?))
                        - (u.number(u.get(this, "_roomAt")?)))
                        / (1000.0),
                )))),
        ))));
        let tail = u.coerce(
            if (u.equals(u.path(this, &["_room", "phase"])?, Number(1.0)))
                || (u.equals(u.path(this, &["_room", "phase"])?, Number(3.0)))
            {
                u.send(u.class("survarium.rooms.RoomsText")?, "clock", &[left])?
            } else {
                if u.equals(u.path(this, &["_room", "phase"])?, Number(2.0)) {
                    u.send(this, "say", &[u.text("st_srp_rooms_in_match")])?
                } else {
                    u.add(&[
                        u.path(this, &["_room", "members", "length"])?,
                        u.text("/"),
                        u.send(
                            u.class("survarium.rooms.RoomsLook")?,
                            "places",
                            &[u.get(this, "_room")?],
                        )?,
                    ])
                }
            },
            Kind::String,
        );
        u.send(
            this,
            "setTab",
            &[u.add(&[
                u.send(this, "say", &[u.text("st_srp_rooms_room")])?,
                u.text(" "),
                tail,
            ])],
        )?;
        Ok(Undefined)
    }

    fn on_hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "show", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn busy(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.set(this, "_busyAt", u.builtin(Builtin::Time, &[])?)?;
        u.set(this, "_stepsAt", u.get(this, "_busyAt")?)?;
        match (|| -> Reply<Option<Value>> {
            u.set(u.get(e, "currentTarget")?, "enabled", Flag(false))?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn pin_refused(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_code", Number(-1.0))?;
        u.send(this, "render", &[])?;
        Ok(Undefined)
    }

    fn on_content_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        let mut ex = Null;
        let mut hits = Null;
        let mut i = Number(0.0);
        let mut hit = Null;
        let mut control = Null;
        let mut nick = Null;
        match (|| -> Reply<Option<Value>> {
            ex = u.cast(e, u.class("scaleform.gfx.MouseEventEx")?);
            if (ex.missing()) || (!u.equals(u.get(ex, "buttonIdx")?, Number(1.0))) {
                return Ok(Some(Undefined));
            }
            hits = if u.equals(u.get(this, "_view")?, u.text("room")) {
                u.path(this, &["roomView", "_roomHits"])?
            } else {
                u.path(this, &["listView", "_listHits"])?
            };
            i = Number(f64::from(
                u.int(Number((u.number(u.get(hits, "length")?)) - (1.0))),
            ));
            while u.compare(i, Number(0.0), Comparison::GreaterEqual) {
                u.iteration()?;
                hit = u.at(hits, i)?;
                control = u.cast(u.get(hit, "control")?, u.class("DisplayObject")?);
                if !(u.truth(u.send(u.path(this, &["look", "presses"])?, "isAt", &[control, e])?)) {
                    i = Number(f64::from(u.int(Number((u.number(i)) - 1.0))));
                    continue;
                }
                nick = u.coerce(
                    if !u.get(hit, "place")?.missing() {
                        u.send(
                            u.get(this, "roomView")?,
                            "wholeName",
                            &[
                                Number(f64::from(u.int(u.get(hit, "place")?))),
                                u.string(u.get(hit, "name")?),
                            ],
                        )?
                    } else {
                        u.string(u.get(hit, "name")?)
                    },
                    Kind::String,
                );
                u.send(
                    u.class("LobbyMenu")?,
                    "showPlayerInfoMenu",
                    &[
                        nick,
                        Number(f64::from(u.int(u.get(hit, "player")?) as u32)),
                        Number(f64::from(u.int(u.get(hit, "how")?) as u32)),
                        this,
                    ],
                )?;
                return Ok(Some(Undefined));
            }
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DESIGN_W", Number(1280.0))?;
        u.set(this, "DESIGN_H", Number(720.0))?;
        u.set(this, "MIN_H", Number(560.0))?;
        u.set(this, "LEFT", Number(75.0))?;
        u.set(this, "RIGHT", Number(68.0))?;
        u.set(this, "TOP", Number(90.0))?;
        u.set(this, "BOTTOM_GAP", Number(12.0))?;
        u.set(
            this,
            "WINDOWS",
            u.list(&[
                u.text("inventory_list"),
                u.text("shop_list"),
                u.text("ranking"),
                u.text("charWindow"),
                u.text("clanWindow"),
                u.text("questWindow"),
                u.text("modifierWindow"),
            ]),
        )?;
        u.set(this, "CODE_MS", Number(8000.0))?;
        u.set(this, "PLAY_OPEN_MS", Number(6000.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let panel = Value::arg(args, 0);

        u.set(this, "_view", u.text("list"))?;
        u.set(this, "_askedAt", Number(-100000.0))?;
        u.set(this, "_stateAskedAt", Number(-100000.0))?;
        u.set(this, "_listAt", Number(-100000.0))?;
        u.set(this, "_rooms", u.list(&[]))?;
        u.set(this, "_code", Number(0.0))?;
        u.set(this, "_codeNumbers", u.list(&[]))?;
        u.set(this, "_pool", u.list(&[]))?;
        u.set(this, "_onlyShown", u.list(&[]))?;
        u.set(this, "_poolTotal", Number(-1.0))?;
        u.set(this, "_botSizes", u.list(&[]))?;
        u.set(this, "_ffaPlayers", Number(10.0))?;
        u.set(this, "_formWanted", Flag(true))?;
        u.set(this, "_formAskedAt", Number(-100000.0))?;
        u.set(this, "_steps", u.list(&[]))?;
        u.set(this, "_nativePlay", Flag(true))?;
        u.set(this, "_tabText", u.text(""))?;
        u.set(this, "_poolAskedAt", Number(-100000.0))?;
        u.set(this, "_roomSig", u.text(""))?;
        u.set(this, "_listSig", u.text(""))?;
        u.set(this, "_windowsSeen", u.record(&[]))?;
        u.set(this, "_offerModal", u.record(&[]))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "_panel", panel)?;
        let tab_class = u.cast(
            u.builtin(Builtin::Definition, &[u.text("ButtonChatTabBottom")])?,
            u.class("Class")?,
        );
        let sample = u.construct(tab_class, &[])?;
        let tab_text = u.cast(u.at(sample, u.text("textField"))?, u.class("TextField")?);
        let format = if !tab_text.missing() {
            u.send(tab_text, "getTextFormat", &[])?
        } else {
            u.construct(u.class("TextFormat")?, &[])?
        };
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onFrame")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(this, "tabLabel", &[])?;
        u.set(this, "name", u.text("srpRoomsWindow"))?;
        u.set(this, "visible", Flag(false))?;
        let backdrop = u.construct(u.class("Sprite")?, &[])?;
        u.set(backdrop, "mouseEnabled", Flag(false))?;
        u.set(backdrop, "mouseChildren", Flag(false))?;
        u.send(this, "addChild", &[backdrop])?;
        let content = u.construct(u.class("Sprite")?, &[])?;
        u.send(this, "addChild", &[content])?;
        u.set(
            this,
            "look",
            u.construct(
                u.class("survarium.rooms.RoomsLook")?,
                &[
                    content,
                    backdrop,
                    u.get(format, "font")?,
                    u.get(format, "bold")?,
                ],
            )?,
        )?;
        u.set(
            this,
            "listView",
            u.construct(u.class("survarium.rooms.RoomsList")?, &[this])?,
        )?;
        u.set(
            this,
            "createView",
            u.construct(u.class("survarium.rooms.RoomsCreate")?, &[this])?,
        )?;
        u.set(
            this,
            "roomView",
            u.construct(u.class("survarium.rooms.RoomsRoom")?, &[this])?,
        )?;
        u.send(
            content,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onContentClick")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                u.path(this, &["look", "onWheel"])?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if !u.get(panel, "parent")?.missing() {
            u.send(u.get(panel, "parent")?, "addChild", &[this])?;
        }
        u.set(
            this,
            "_timer",
            u.construct(u.class("Timer")?, &[Number(1000.0), Number(0.0)])?,
        )?;
        u.send(
            u.get(this, "_timer")?,
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER")?,
                u.get(this, "onTimer")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        let known = u.coerce(
            u.get(u.class("survarium.controls.PlayerInfo")?, "nickname")?,
            Kind::String,
        );
        u.set(
            this,
            "_account",
            if (!known.missing()) && (!u.equals(known, u.text(""))) {
                known
            } else {
                Null
            },
        )?;
        u.send(this, "layout", &[])?;
        Ok(Undefined)
    }
}

pub mod rooms_wire {
    use super::*;
    pub const ROOMS_WIRE: Panel = Panel {
        name: "survarium.rooms.RoomsWire",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("FIRST", Kind::Int),
            Field("LIST", Kind::Int),
            Field("STATE", Kind::Int),
            Field("LEAVE", Kind::Int),
            Field("PLAY", Kind::Int),
            Field("UNQUEUE", Kind::Int),
            Field("JOIN_MATCH", Kind::Int),
            Field("SETTINGS", Kind::Int),
            Field("CHAT", Kind::Int),
            Field("FRIEND_ROOMS", Kind::Int),
            Field("START", Kind::Int),
            Field("MOVE", Kind::Int),
            Field("QUEUE", Kind::Int),
            Field("VOTE", Kind::Int),
            Field("POOL", Kind::Int),
            Field("KICK", Kind::Int),
            Field("PIN", Kind::Int),
            Field("JOIN", Kind::Int),
            Field("MEMBERS", Kind::Int),
            Field("OFFER", Kind::Int),
            Field("PRESET", Kind::Int),
            Field("PRESET_STEP", Kind::Int),
            Field("LAST", Kind::Int),
            Field("LIST_ASK_ROWS", Kind::Int),
            Field("POOL_ASK_ROWS", Kind::Int),
            Field("MEMBERS_MAX", Kind::Int),
            Field("LEVEL_ANY", Kind::Int),
            Field("BITS_PER_CHUNK", Kind::Int),
            Field("POOL_BITS", Kind::Int),
            Field("PIN_DIGITS", Kind::Int),
            Field("CARDS_MOST", Kind::Int),
            Field("KICK_CHECKS", Kind::Int),
            Method("createText", create_text),
            Method("sendCreate", send_create),
            Method("poolPages", pool_pages),
            Method("bitIn", bit_in),
            Method("send", send),
            Method("owns", owns),
            Method("listKind", list_kind),
            Method("stateKind", state_kind),
            Method("voteCard", vote_card),
            Method("fields", fields),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn create_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pin = u.coerce(Value::arg(args, 0), Kind::String);
        let bots = Flag(u.truth(Value::arg(args, 1)));
        let bot_size = Number(f64::from(u.int(Value::arg(args, 2))));
        let version = Number(f64::from(u.int(Value::arg(args, 3))));
        let picked = Value::arg(args, 4);

        let mut index: Value;
        let mut k: Value;

        let nibbles = u.list(&[]);
        {
            let iteration_values = picked;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                index = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                if (u.compare(index, Number(0.0), Comparison::Less))
                    || (u.compare(index, u.get(this, "POOL_BITS")?, Comparison::GreaterEqual))
                {
                    continue;
                }
                k = Number(f64::from(
                    u.int(Number(f64::from((u.int(index)).wrapping_shr(2_i32 as u32)))),
                ));

                while u.compare(u.get(nibbles, "length")?, k, Comparison::LessEqual) {
                    u.iteration()?;
                    u.send(nibbles, "push", &[Number(0.0)])?;
                }
                {
                    let target_obj = nibbles;
                    let key_at = k;
                    u.put(
                        target_obj,
                        key_at,
                        Number(f64::from(
                            u.int(u.at(target_obj, key_at)?)
                                | u.int(Number(f64::from((1_i32).wrapping_shl(
                                    u.int(Number(f64::from(u.int(index) & 3_i32))) as u32,
                                )))),
                        )),
                    )?
                };
            }
        }
        let mut pool = u.text("");
        let mut n = Number(0.0);
        while u.compare(n, u.get(nibbles, "length")?, Comparison::Less) {
            u.iteration()?;
            pool = u.coerce(
                u.plus(
                    pool,
                    u.send(
                        Number(f64::from(u.int(u.at(nibbles, n)?))),
                        "toString",
                        &[Number(16.0)],
                    )?,
                ),
                Kind::String,
            );
            n = Number(f64::from(u.int(Number((u.number(n)) + 1.0))));
        }
        Ok(u.coerce(
            u.add(&[
                u.text("S1C;"),
                if u.truth(bots) {
                    u.text("B")
                } else {
                    u.text("P")
                },
                pin,
                u.text(";"),
                pool,
                if u.truth(bots) {
                    u.add(&[
                        u.text(";"),
                        bot_size,
                        if !u.equals(version, Number(0.0)) {
                            u.plus(u.text(";"), version)
                        } else {
                            u.text("")
                        },
                    ])
                } else {
                    u.text("")
                },
            ]),
            Kind::String,
        ))
    }

    fn send_create(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("find_players"), text],
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn pool_pages(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let total = Number(f64::from(u.int(Value::arg(args, 0))));
        let rows = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(Number(f64::from(u.int(
            if u.compare(rows, Number(0.0), Comparison::Greater) {
                Number(f64::from(u.int(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number((u.number(total)) / (u.number(rows)))],
                )?)))
            } else {
                Number(1.0)
            },
        ))))
    }

    fn bit_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bits = Value::arg(args, 0);
        let index = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(Flag(!u.equals(
            Number(f64::from(
                u.int(Number(f64::from(u.int(u.at(
                    bits,
                    Number(f64::from(u.int(Number(
                        (u.number(index)) / (u.number(u.get(this, "BITS_PER_CHUNK")?)),
                    )))),
                )?) as u32)))
                    & u.int(Number(f64::from(
                        (1_i32).wrapping_shl(u.int(Number(
                            (u.number(index)) % (u.number(u.get(this, "BITS_PER_CHUNK")?)),
                        )) as u32),
                    ))),
            )),
            Number(0.0),
        )))
    }

    fn send(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let start = Number(f64::from(u.int(Value::arg(args, 0))));
        let count = Number(f64::from(u.int(Value::arg(args, 1))));
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("request_players_range"), start, count],
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn owns(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        if ((rows.missing()) || (u.equals(u.get(rows, "length")?, Number(0.0))))
            || (u.at(rows, Number(0.0))?.missing())
        {
            return Ok(Flag(false));
        }
        let place = Number(u.number(u.get(u.at(rows, Number(0.0))?, "place")?));
        Ok(Flag(
            !(u.truth({
                let test = Flag(u.compare(place, u.get(this, "FIRST")?, Comparison::Less));
                if u.truth(test) {
                    test
                } else {
                    Flag(u.compare(place, u.get(this, "LAST")?, Comparison::Greater))
                }
            })),
        ))
    }

    fn list_kind(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = u.coerce(Value::arg(args, 0), Kind::String);
        if u.truth(u.send(u.pattern("^[0-3]$", "")?, "test", &[field])?) {
            return Ok(Number(f64::from(u.int(Number(f64::from(u.int(field)))))));
        }
        Ok(Number(f64::from(u.int(Number(1.0)))))
    }

    fn state_kind(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let pin = u.coerce(Value::arg(args, 0), Kind::String);
        let rows = Value::arg(args, 1);

        let kind = Number(f64::from(u.int(if u.equals(pin, u.text("0")) {
            Number(0.0)
        } else {
            Number(1.0)
        })));
        let mut k = Number(f64::from(u.int(Number(1.0))));
        while u.compare(k, u.get(rows, "length")?, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                u.at(u.send(this, "fields", &[u.at(rows, k)?])?, Number(0.0))?,
                u.text("B"),
            ) {
                return Ok(Number(f64::from(
                    u.int(Number(f64::from(u.int(kind) | 2_i32))),
                )));
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(kind))))
    }

    fn vote_card(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let r = Value::arg(args, 0);

        let left: Value;
        let right: Value;
        let mode = Number(f64::from(u.int(
            if u.compare(u.get(r, "length")?, Number(5.0), Comparison::Greater) {
                Number(f64::from(u.int(u.at(r, Number(5.0))?)))
            } else {
                Number(0.0)
            },
        )));
        let mut factions = Null;
        if (u.equals(mode, Number(21.0)))
            && (u.compare(u.get(r, "length")?, Number(8.0), Comparison::GreaterEqual))
        {
            left = Number(f64::from(
                u.int(Number(f64::from(u.int(u.at(r, Number(6.0))?)))),
            ));
            right = Number(f64::from(
                u.int(Number(f64::from(u.int(u.at(r, Number(7.0))?)))),
            ));
            if ((((!u.equals(left, right))
                && (u.compare(left, Number(1.0), Comparison::GreaterEqual)))
                && (u.compare(left, Number(4.0), Comparison::LessEqual)))
                && (u.compare(right, Number(1.0), Comparison::GreaterEqual)))
                && (u.compare(right, Number(4.0), Comparison::LessEqual))
            {
                factions = u.list(&[left, right]);
            }
        }
        Ok(u.record(&[
            ("map", Number(f64::from(u.int(u.at(r, Number(2.0))?)))),
            ("votes", Number(f64::from(u.int(u.at(r, Number(3.0))?)))),
            ("mine", Flag(u.equals(u.at(r, Number(4.0))?, u.text("1")))),
            ("mode", mode),
            ("factions", factions),
        ]))
    }

    fn fields(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        if (row.missing()) || (u.get(row, "nickname")?.missing()) {
            return Ok(u.list(&[]));
        }
        u.send(u.string(u.get(row, "nickname")?), "split", &[u.text(";")])
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FIRST", Number(2060000000.0))?;
        u.set(this, "LIST", u.get(this, "FIRST")?)?;
        u.set(this, "STATE", u.plus(u.get(this, "FIRST")?, Number(1.0)))?;
        u.set(this, "LEAVE", u.plus(u.get(this, "FIRST")?, Number(2.0)))?;
        u.set(this, "PLAY", u.plus(u.get(this, "FIRST")?, Number(6.0)))?;
        u.set(this, "UNQUEUE", u.plus(u.get(this, "FIRST")?, Number(7.0)))?;
        u.set(
            this,
            "JOIN_MATCH",
            u.plus(u.get(this, "FIRST")?, Number(8.0)),
        )?;
        u.set(this, "SETTINGS", u.plus(u.get(this, "FIRST")?, Number(9.0)))?;
        u.set(this, "CHAT", u.plus(u.get(this, "FIRST")?, Number(30.0)))?;
        u.set(
            this,
            "FRIEND_ROOMS",
            u.plus(u.get(this, "FIRST")?, Number(40.0)),
        )?;
        u.set(this, "START", u.plus(u.get(this, "FIRST")?, Number(41.0)))?;
        u.set(this, "MOVE", u.plus(u.get(this, "FIRST")?, Number(20000.0)))?;
        u.set(
            this,
            "QUEUE",
            u.plus(u.get(this, "FIRST")?, Number(200000.0)),
        )?;
        u.set(this, "VOTE", u.plus(u.get(this, "FIRST")?, Number(50.0)))?;
        u.set(this, "POOL", u.plus(u.get(this, "FIRST")?, Number(10.0)))?;
        u.set(this, "KICK", u.plus(u.get(this, "FIRST")?, Number(100.0)))?;
        u.set(this, "PIN", u.plus(u.get(this, "FIRST")?, Number(10000.0)))?;
        u.set(
            this,
            "JOIN",
            u.plus(u.get(this, "FIRST")?, Number(100000.0)),
        )?;
        u.set(
            this,
            "MEMBERS",
            u.plus(u.get(this, "FIRST")?, Number(300000.0)),
        )?;
        u.set(
            this,
            "OFFER",
            u.plus(u.get(this, "FIRST")?, Number(400000.0)),
        )?;
        u.set(
            this,
            "PRESET",
            u.plus(u.get(this, "FIRST")?, Number(500000.0)),
        )?;
        u.set(this, "PRESET_STEP", Number(100000.0))?;
        u.set(
            this,
            "LAST",
            u.plus(u.get(this, "FIRST")?, Number(19999999.0)),
        )?;
        u.set(this, "LIST_ASK_ROWS", Number(32.0))?;
        u.set(this, "POOL_ASK_ROWS", Number(255.0))?;
        u.set(this, "MEMBERS_MAX", Number(20.0))?;
        u.set(this, "BITS_PER_CHUNK", Number(16.0))?;
        u.set(this, "POOL_BITS", Number(512.0))?;
        u.set(this, "PIN_DIGITS", Number(4.0))?;
        u.set(this, "CARDS_MOST", Number(8.0))?;
        u.set(this, "KICK_CHECKS", Number(495.0))?;
        Ok(Undefined)
    }
}
