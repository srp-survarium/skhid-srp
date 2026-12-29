use super::*;

pub mod face_button {
    use super::*;
    pub const FACE_BUTTON: Panel = Panel {
        name: "survarium.face.FaceButton",
        base: "survarium.controls.PanelButton",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_choice", Kind::Reference),
            Method("onLabel", on_label),
            Method("onChoice", on_choice),
        ],
        start: None,
        create: Some(build),
    };

    fn on_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "text", value)?;
        Ok(Undefined)
    }

    fn on_choice(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "visible",
            Flag(!u.equals(u.path(this, &["_choice", "count"])?, Number(1.0))),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(u.number(Value::arg(args, 0)));
        let h = Number(u.number(Value::arg(args, 1)));
        u.base_init(this, "survarium.controls.PanelButton", &[w, h])?;
        u.set(this, "name", u.text("btn_face"))?;
        u.set(
            this,
            "_choice",
            u.send(u.class("survarium.face.FaceChoice")?, "shared", &[])?,
        )?;
        u.send(
            u.get(this, "_choice")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "onChoice")?,
            ],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "onLabel")?, u.text("st_srp_face")],
        )?;
        u.send(this, "onChoice", &[Null])?;
        Ok(Undefined)
    }
}

pub mod face_choice {
    use super::*;
    pub const FACE_CHOICE: Panel = Panel {
        name: "survarium.face.FaceChoice",
        base: "EventDispatcher",
        interfaces: &[],
        shared: &[
            Field("_shared", Kind::Reference),
            Field("FACES_FIRST", Kind::Int),
            Field("FACES_LAST", Kind::Int),
            Field("FACE_CHOOSE", Kind::Int),
            Field("FACES_MAX", Kind::Int),
            Field("STATED", Kind::Int),
            Field("CHOSEN", Kind::Int),
            Field("REFUSED", Kind::Int),
            Method("shared", shared),
            Method("told", told),
            Method("take", take),
        ],
        instance: &[
            Field("_count", Kind::Int),
            Field("_face", Kind::Int),
            Field("_shown", Kind::Int),
            Field("_asked", Kind::Int),
            Read("count", get_count),
            Read("shown", get_shown),
            Method("pick", pick),
            Method("answer", answer),
            Method("said", said),
            Method("askNext", ask_next),
            Method("changed", changed),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_shared")?.missing() {
            u.set(
                this,
                "_shared",
                u.construct(u.class("survarium.face.FaceChoice")?, &[])?,
            )?;
        }
        u.get(this, "_shared")
    }

    fn told(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let face = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let count = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        u.send(
            u.send(this, "shared", &[])?,
            "said",
            &[u.get(this, "STATED")?, face, count],
        )?;
        Ok(Undefined)
    }

    fn take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rows = Value::arg(args, 0);

        if ((rows.missing()) || (u.equals(u.get(rows, "length")?, Number(0.0))))
            || (u.at(rows, Number(0.0))?.missing())
        {
            return Ok(Flag(false));
        }
        let place = Number(u.number(u.get(u.at(rows, Number(0.0))?, "place")?));
        if (u.compare(place, u.get(this, "FACES_FIRST")?, Comparison::Less))
            || (u.compare(place, u.get(this, "FACES_LAST")?, Comparison::Greater))
        {
            return Ok(Flag(false));
        }
        u.send(
            u.send(this, "shared", &[])?,
            "answer",
            &[u.string(u.get(u.at(rows, Number(0.0))?, "nickname")?)],
        )?;
        Ok(Flag(true))
    }

    fn get_count(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_count")?))))
    }

    fn get_shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_shown")?))))
    }

    fn pick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let face = Number(f64::from(u.int(Value::arg(args, 0))));
        if ((u.compare(face, Number(0.0), Comparison::Less))
            || (u.compare(face, u.get(this, "_count")?, Comparison::GreaterEqual)))
            || (u.equals(face, u.get(this, "_shown")?))
        {
            return Ok(Undefined);
        }
        u.set(this, "_shown", face)?;
        u.send(this, "changed", &[])?;
        u.send(this, "askNext", &[])?;
        Ok(Undefined)
    }

    fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = u.coerce(Value::arg(args, 0), Kind::String);

        let head = u.send(row, "split", &[u.text(";")])?;
        if (u.compare(u.get(head, "length")?, Number(4.0), Comparison::Less))
            || (!u.equals(u.at(head, Number(0.0))?, u.text("F1")))
        {
            return Ok(Undefined);
        }
        u.send(
            this,
            "said",
            &[
                Number(f64::from(u.int(u.at(head, Number(1.0))?))),
                Number(f64::from(u.int(u.at(head, Number(2.0))?))),
                Number(f64::from(u.int(u.at(head, Number(3.0))?))),
            ],
        )?;
        Ok(Undefined)
    }

    fn said(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let done = Number(f64::from(u.int(Value::arg(args, 0))));
        let face = Number(f64::from(u.int(Value::arg(args, 1))));
        let count = Number(f64::from(u.int(Value::arg(args, 2))));

        if ((u.compare(count, Number(1.0), Comparison::Less))
            || (u.compare(face, Number(0.0), Comparison::Less)))
            || (u.compare(face, count, Comparison::GreaterEqual))
        {
            return Ok(Undefined);
        }
        let picked = Flag(u.truth({
            let test = Flag(u.compare(u.get(this, "_count")?, Number(0.0), Comparison::Greater));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(this, "_shown")?, u.get(this, "_face")?))
            }
        }));
        let asked = Number(f64::from(u.int(u.get(this, "_asked")?)));
        u.set(this, "_asked", Number(-1.0))?;
        u.set(
            this,
            "_count",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    count,
                    u.get(u.class("survarium.face.FaceChoice")?, "FACES_MAX")?,
                ],
            )?,
        )?;
        u.set(this, "_face", face)?;
        if ((!(u.truth(picked)))
            || (u.compare(
                u.get(this, "_shown")?,
                u.get(this, "_count")?,
                Comparison::GreaterEqual,
            )))
            || ((u.equals(
                done,
                u.get(u.class("survarium.face.FaceChoice")?, "REFUSED")?,
            )) && (u.equals(u.get(this, "_shown")?, asked)))
        {
            u.set(this, "_shown", face)?;
        }
        u.send(this, "changed", &[])?;
        u.send(this, "askNext", &[])?;
        Ok(Undefined)
    }

    fn ask_next(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.compare(
            u.get(this, "_asked")?,
            Number(0.0),
            Comparison::GreaterEqual,
        )) || (u.equals(u.get(this, "_shown")?, u.get(this, "_face")?))
        {
            return Ok(Undefined);
        }
        u.set(this, "_asked", u.get(this, "_shown")?)?;
        match (|| -> Reply<Option<Value>> {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("request_players_range"),
                    u.plus(
                        u.get(u.class("survarium.face.FaceChoice")?, "FACE_CHOOSE")?,
                        u.get(this, "_shown")?,
                    ),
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

    fn changed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FACES_FIRST", Number(2097000000.0))?;
        u.set(
            this,
            "FACES_LAST",
            u.plus(u.get(this, "FACES_FIRST")?, Number(99.0)),
        )?;
        u.set(
            this,
            "FACE_CHOOSE",
            u.plus(u.get(this, "FACES_FIRST")?, Number(10.0)),
        )?;
        u.set(
            this,
            "FACES_MAX",
            u.plus(
                Number(
                    (u.number(u.get(this, "FACES_LAST")?))
                        - (u.number(u.get(this, "FACE_CHOOSE")?)),
                ),
                Number(1.0),
            ),
        )?;
        u.set(this, "CHOSEN", Number(1.0))?;
        u.set(this, "REFUSED", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_asked", Number(-1.0))?;
        u.base_init(this, "EventDispatcher", &[])?;
        Ok(Undefined)
    }
}

pub mod face_window {
    use super::*;
    pub const FACE_WINDOW: Panel = Panel {
        name: "survarium.face.FaceWindow",
        base: "survarium.rooms.CardWindow",
        interfaces: &[],
        shared: &[
            Field("PICTURE", Kind::String),
            Field("CARD_W", Kind::Int),
            Field("CARD_H", Kind::Int),
            Field("BAND_H", Kind::Int),
            Field("NAME_SIZE", Kind::Int),
            Field("NUMBER_SIZE", Kind::Int),
            Field("ROW_MOST", Kind::Int),
            Method("columnsOf", columns_of),
        ],
        instance: &[
            Field("_choice", Kind::Reference),
            Method("onChoice", on_choice),
            Method("rebuild", rebuild),
            Method("labels", labels),
            Method("picture", picture),
            Method("pressed", pressed),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn columns_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let count = Number(f64::from(u.int(Value::arg(args, 0))));

        let rows = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(count)) / (u.number(u.get(this, "ROW_MOST")?)),
            )],
        )?)));
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(1.0),
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(count))
                            / (u.number(u.send(u.class("Math")?, "max", &[Number(1.0), rows])?)),
                    )],
                )?,
            ],
        )?))))
    }

    fn on_choice(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.compare(
            u.path(this, &["_choice", "count"])?,
            Number(1.0),
            Comparison::LessEqual,
        ) {
            u.send(this, "close", &[])?;
        }
        if !u.equals(u.path(this, &["_choice", "count"])?, u.get(this, "count")?) {
            u.send(this, "rebuild", &[])?;
        } else {
            u.send(this, "mark", &[u.path(this, &["_choice", "shown"])?])?;
        }
        Ok(Undefined)
    }

    fn rebuild(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let font = u.send(u.class("survarium.rooms.CardWindow")?, "gameFont", &[])?;
        let pictures = u.list(&[]);
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_choice", "count"])?, Comparison::Less) {
            u.iteration()?;
            u.send(pictures, "push", &[u.send(this, "picture", &[i, font])?])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(
            this,
            "build",
            &[
                pictures,
                u.send(
                    u.class("survarium.face.FaceWindow")?,
                    "columnsOf",
                    &[u.get(pictures, "length")?],
                )?,
            ],
        )?;
        u.send(
            this,
            "labels",
            &[u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_face")],
            )?],
        )?;
        u.send(this, "mark", &[u.path(this, &["_choice", "shown"])?])?;
        Ok(Undefined)
    }

    fn labels(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let title = u.coerce(Value::arg(args, 0), Kind::String);

        u.send(this, "setTitle", &[u.send(title, "toUpperCase", &[])?])?;
        let mut i = Number(0.0);
        while u.compare(i, u.get(this, "count")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                this,
                "setLabel",
                &[
                    i,
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "format",
                        &[u.text("st_srp_face_card"), u.plus(i, Number(1.0))],
                    )?,
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn picture(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let face = Number(f64::from(u.int(Value::arg(args, 0))));
        let font = Value::arg(args, 1);
        let mut cls = Null;

        match (|| -> Reply<Option<Value>> {
            cls = u.cast(
                u.builtin(
                    Builtin::Definition,
                    &[u.plus(
                        u.get(u.class("survarium.face.FaceWindow")?, "PICTURE")?,
                        face,
                    )],
                )?,
                u.class("Class")?,
            );
            Ok(Some(u.send(
                u.class("survarium.rooms.RoomsLook")?,
                "card",
                &[
                    u.cast(u.construct(cls, &[])?, u.class("BitmapData")?),
                    u.get(u.class("survarium.face.FaceWindow")?, "CARD_W")?,
                    u.get(u.class("survarium.face.FaceWindow")?, "CARD_H")?,
                ],
            )?))
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        let card = u.construct(u.class("Sprite")?, &[])?;
        let m = u.construct(u.class("Matrix")?, &[])?;
        u.send(
            m,
            "createGradientBox",
            &[
                u.get(u.class("survarium.face.FaceWindow")?, "CARD_W")?,
                u.get(u.class("survarium.face.FaceWindow")?, "CARD_H")?,
                Number((u.number(u.get(u.class("Math")?, "PI")?)) / (2.0)),
            ],
        )?;
        u.send(
            u.get(card, "graphics")?,
            "beginGradientFill",
            &[
                u.get(u.class("GradientType")?, "LINEAR")?,
                u.list(&[Number(2897212.0), Number(724754.0)]),
                u.list(&[Number(1.0), Number(1.0)]),
                u.list(&[Number(0.0), Number(255.0)]),
                m,
            ],
        )?;
        u.send(
            u.get(card, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.face.FaceWindow")?, "CARD_W")?,
                u.get(u.class("survarium.face.FaceWindow")?, "CARD_H")?,
            ],
        )?;
        u.send(u.get(card, "graphics")?, "endFill", &[])?;
        let number = u.construct(u.class("TextField")?, &[])?;
        u.set(
            number,
            "defaultTextFormat",
            u.construct(
                u.class("TextFormat")?,
                &[
                    u.get(font, "font")?,
                    u.get(u.class("survarium.face.FaceWindow")?, "NUMBER_SIZE")?,
                    Number(9675695.0),
                    u.get(font, "bold")?,
                ],
            )?,
        )?;
        u.set(number, "embedFonts", Flag(true))?;
        u.set(number, "selectable", Flag(false))?;
        u.set(number, "mouseEnabled", Flag(false))?;
        u.set(
            number,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(number, "text", u.string(u.plus(face, Number(1.0))))?;
        u.set(
            number,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    ((u.number(u.get(u.class("survarium.face.FaceWindow")?, "CARD_W")?))
                        - (u.number(u.get(number, "width")?)))
                        / (2.0),
                )],
            )?,
        )?;
        u.set(
            number,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (((u.number(u.get(u.class("survarium.face.FaceWindow")?, "CARD_H")?))
                        - (u.number(u.get(u.class("survarium.face.FaceWindow")?, "BAND_H")?)))
                        - (u.number(u.get(number, "height")?)))
                        / (2.0),
                )],
            )?,
        )?;
        u.send(card, "addChild", &[number])?;
        Ok(card)
    }

    fn pressed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let card = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(u.get(this, "_choice")?, "pick", &[card])?;
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PICTURE", u.text("SrpFace"))?;
        u.set(this, "CARD_W", Number(140.0))?;
        u.set(this, "CARD_H", Number(180.0))?;
        u.set(this, "BAND_H", Number(40.0))?;
        u.set(this, "NAME_SIZE", Number(18.0))?;
        u.set(this, "NUMBER_SIZE", Number(56.0))?;
        u.set(this, "ROW_MOST", Number(6.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(
            this,
            "survarium.rooms.CardWindow",
            &[
                u.get(u.class("survarium.face.FaceWindow")?, "CARD_W")?,
                u.get(u.class("survarium.face.FaceWindow")?, "CARD_H")?,
                u.get(u.class("survarium.face.FaceWindow")?, "BAND_H")?,
                u.get(u.class("survarium.face.FaceWindow")?, "NAME_SIZE")?,
            ],
        )?;
        u.set(this, "name", u.text("srpFaceWindow"))?;
        u.set(
            this,
            "_choice",
            u.send(u.class("survarium.face.FaceChoice")?, "shared", &[])?,
        )?;
        u.send(
            u.get(this, "_choice")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "onChoice")?,
            ],
        )?;
        u.send(this, "rebuild", &[])?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "labels")?, u.text("st_srp_face")],
        )?;
        Ok(Undefined)
    }
}
