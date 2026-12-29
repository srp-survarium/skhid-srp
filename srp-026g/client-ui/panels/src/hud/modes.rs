use super::*;

pub mod artefact_hunt_look {
    use super::*;
    pub const ARTEFACT_HUNT_LOOK: Panel = Panel {
        name: "survarium.modes.ArtefactHuntLook",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("OWN", Kind::Uint),
            Field("ENEMY", Kind::Uint),
            Field("NOBODY", Kind::Uint),
            Field("GLOW", Kind::Uint),
            Field("SUDDEN", Kind::Uint),
            Field("RADIUS", Kind::Number),
            Field("RING", Kind::Number),
            Method("teamColour", team_colour),
            Method("drawPip", draw_pip),
            Method("drawOrb", draw_orb),
            Method("glow", glow),
            Method("text", text),
            Method("clock", clock),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn team_colour(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team = Number(f64::from(u.int(Value::arg(args, 0))));
        let state = Value::arg(args, 1);
        Ok(Number(f64::from(
            u.int(if u.compare(team, Number(0.0), Comparison::Less) {
                u.get(this, "NOBODY")?
            } else {
                if u.truth(u.send(state, "isOwn", &[team])?) {
                    u.get(this, "OWN")?
                } else {
                    u.get(this, "ENEMY")?
                }
            }) as u32,
        )))
    }

    fn draw_pip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let fill = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let alpha = Number(u.number(Value::arg(args, 2)));
        let part = Number(u.number(Value::arg(args, 3)));
        u.send(g, "beginFill", &[Number(0.0), Number(0.45)])?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                u.plus(u.get(this, "RADIUS")?, u.get(this, "RING")?),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(g, "beginFill", &[fill, alpha])?;
        u.send(
            g,
            "drawCircle",
            &[Number(0.0), Number(0.0), u.get(this, "RADIUS")?],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            u.class("survarium.controls.ResearchUnits")?,
            "drawRing",
            &[
                g,
                u.get(this, "RADIUS")?,
                u.get(this, "RING")?,
                part,
                u.get(this, "GLOW")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn draw_orb(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let radius = Number(u.number(Value::arg(args, 1)));
        let bright = Flag(u.truth(Value::arg(args, 2)));
        u.send(
            g,
            "lineStyle",
            &[
                u.send(
                    u.class("Math")?,
                    "max",
                    &[Number(1.0), Number((u.number(radius)) * (0.16))],
                )?,
                u.get(this, "GLOW")?,
                if u.truth(bright) {
                    Number(0.85)
                } else {
                    Number(0.35)
                },
            ],
        )?;
        u.send(g, "drawCircle", &[Number(0.0), Number(0.0), radius])?;
        u.send(g, "lineStyle", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                u.get(this, "GLOW")?,
                if u.truth(bright) {
                    Number(1.0)
                } else {
                    Number(0.4)
                },
            ],
        )?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                Number((u.number(radius)) * (0.56)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        u.send(
            g,
            "beginFill",
            &[
                Number(16777215.0),
                if u.truth(bright) {
                    Number(0.9)
                } else {
                    Number(0.3)
                },
            ],
        )?;
        u.send(
            g,
            "drawCircle",
            &[
                Number((-(u.number(radius))) * (0.18)),
                Number((-(u.number(radius))) * (0.18)),
                Number((u.number(radius)) * (0.2)),
            ],
        )?;
        u.send(g, "endFill", &[])?;
        Ok(Undefined)
    }

    fn glow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let strength = Number(u.number(args.first().copied().unwrap_or(Number(2.0))));
        u.construct(
            u.class("GlowFilter")?,
            &[
                u.get(this, "GLOW")?,
                Number(0.9),
                Number(6.0),
                Number(6.0),
                strength,
            ],
        )
    }

    fn text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let source = Value::arg(args, 0);
        let size = Number(u.number(Value::arg(args, 1)));
        let colour = Number(f64::from(
            u.int(args.get(2).copied().unwrap_or(Number(16777215.0))) as u32,
        ));

        let format = if u.compare(u.get(source, "length")?, Number(0.0), Comparison::Greater) {
            u.send(source, "getTextFormat", &[])?
        } else {
            u.get(source, "defaultTextFormat")?
        };
        let field = u.construct(u.class("TextField")?, &[])?;
        u.set(format, "size", size)?;
        u.set(format, "color", colour)?;
        u.set(format, "align", u.text("center"))?;
        u.set(field, "defaultTextFormat", format)?;
        u.set(field, "embedFonts", u.get(source, "embedFonts")?)?;
        u.set(field, "selectable", Flag(false))?;
        u.set(field, "mouseEnabled", Flag(false))?;
        u.set(field, "multiline", Flag(false))?;
        u.set(field, "wordWrap", Flag(false))?;
        u.set(
            field,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "CENTER")?,
        )?;
        u.set(
            field,
            "filters",
            u.list(&[u.construct(
                u.class("GlowFilter")?,
                &[
                    Number(0.0),
                    Number(0.9),
                    Number(3.0),
                    Number(3.0),
                    Number(3.0),
                ],
            )?]),
        )?;
        u.set(field, "visible", Flag(false))?;
        Ok(field)
    }

    fn clock(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let ms = Number(u.number(Value::arg(args, 0)));

        let mut seconds = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.send(u.class("Math")?, "max", &[Number(0.0), ms])?)) / (1000.0),
            )],
        )?)));
        let minutes = Number(f64::from(u.int(Number(f64::from(
            u.int(Number((u.number(seconds)) / (60.0))),
        )))));
        seconds = Number(f64::from(u.int(Number((u.number(seconds)) % (60.0)))));
        Ok(u.coerce(
            u.add(&[
                if u.compare(minutes, Number(10.0), Comparison::Less) {
                    u.text("0")
                } else {
                    u.text("")
                },
                minutes,
                u.text(":"),
                if u.compare(seconds, Number(10.0), Comparison::Less) {
                    u.text("0")
                } else {
                    u.text("")
                },
                seconds,
            ]),
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "OWN", Number(4037352.0))?;
        u.set(this, "ENEMY", Number(15221821.0))?;
        u.set(this, "NOBODY", Number(9079434.0))?;
        u.set(this, "GLOW", Number(16049826.0))?;
        u.set(this, "SUDDEN", Number(16758062.0))?;
        u.set(this, "RADIUS", Number(14.0))?;
        u.set(this, "RING", Number(4.0))?;
        Ok(Undefined)
    }
}

pub mod artefact_hunt_row {
    use super::*;
    pub const ARTEFACT_HUNT_ROW: Panel = Panel {
        name: "survarium.modes.ArtefactHuntRow",
        base: "survarium.controls.TopRow",
        interfaces: &[],
        shared: &[
            Field("RADIUS", Kind::Number),
            Field("RING", Kind::Number),
            Field("OWN_CARRY", Kind::Number),
            Field("TOP", Kind::Number),
            Field("GAP", Kind::Number),
        ],
        instance: &[
            Field("_pip", Kind::Reference),
            Field("_caption", Kind::Reference),
            Field("_sudden", Kind::Reference),
            Field("_banner", Kind::Reference),
            Field("_lines", Kind::Reference),
            Field("_state", Kind::Reference),
            Field("_pipFill", Kind::Uint),
            Field("_pipAlpha", Kind::Number),
            Field("_pipPart", Kind::Number),
            Field("_pipBright", Kind::Boolean),
            Field("_pipScale", Kind::Number),
            Field("_captionColour", Kind::Number),
            Field("wave", Kind::Reference),
            Field("_clock", Kind::Reference),
            Method("draw", draw),
            Method("clear", clear),
            Method("tick", tick),
            Method("clockBox", clock_box),
            Method("drawPip", draw_pip),
            Method("caption", caption),
            Method("captionColour", caption_colour),
            Method("banner", banner),
            Method("line", line),
            Read("contentBottom", get_content_bottom),
            Read("texts", get_texts),
            Read("carryScale", get_carry_scale),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn draw(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));
        u.set(this, "_state", state)?;
        u.send(this, "tick", &[now])?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_state", Null)?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn tick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));

        let s = u.get(this, "_state")?;
        let shown = Flag(u.truth({
            let test = Flag(!s.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.get(s, "phase")?, Number(0.0)))
            }
        }));
        if !u.equals(u.get(this, "visible")?, shown) {
            u.set(this, "visible", shown)?;
        }
        if !(u.truth(shown)) {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "wave")?,
            "draw",
            &[
                s,
                now,
                if u.compare(
                    u.send(s, "waveLeftAt", &[now])?,
                    Number(0.0),
                    Comparison::Greater,
                ) {
                    u.send(this, "clockBox", &[])?
                } else {
                    Null
                },
            ],
        )?;
        u.send(this, "drawPip", &[s, now])?;
        let mut y = Number(u.number(u.plus(
            Number(
                (u.number(u.plus(
                    u.get(u.class("survarium.modes.ArtefactHuntRow")?, "RADIUS")?,
                    u.get(u.class("survarium.modes.ArtefactHuntRow")?, "RING")?,
                ))) * (u.number(u.path(this, &["_pip", "scaleY"])?)),
            ),
            u.get(u.class("survarium.modes.ArtefactHuntRow")?, "GAP")?,
        )));
        y = Number(u.number(u.send(
            this,
            "line",
            &[
                u.get(this, "_sudden")?,
                if !u.equals(u.get(s, "sudden")?, Number(0.0)) {
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_hud_artefact_hunt_sudden_death")],
                    )?
                } else {
                    u.text("")
                },
                y,
            ],
        )?));
        let caption = u.coerce(u.send(this, "caption", &[s, now])?, Kind::String);
        let colour = Number(f64::from(u.int(u.send(this, "captionColour", &[s])?) as u32));
        let recolour = Flag(u.truth({
            let test = Flag(!u.equals(u.path(this, &["_caption", "text"])?, caption));
            if u.truth(test) {
                test
            } else {
                Flag(!u.equals(colour, u.get(this, "_captionColour")?))
            }
        }));
        y = Number(u.number(u.send(this, "line", &[u.get(this, "_caption")?, caption, y])?));
        if u.truth(recolour) {
            u.set(u.get(this, "_caption")?, "textColor", colour)?;
            u.set(this, "_captionColour", colour)?;
        }
        u.send(
            this,
            "line",
            &[
                u.get(this, "_banner")?,
                u.send(this, "banner", &[s, now])?,
                u.plus(y, Number(2.0)),
            ],
        )?;
        Ok(Undefined)
    }

    fn clock_box(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let clock = u.send(this, "_clock", &[])?;
        if (((((clock.missing()) || (u.get(clock, "stage")?.missing()))
            || (!(u.truth(u.get(clock, "visible")?))))
            || (u.get(this, "parent")?.missing()))
            || (u.get(clock, "textField")?.missing()))
            || (u.equals(
                u.path(clock, &["textField", "text", "length"])?,
                Number(0.0),
            ))
        {
            return Ok(Null);
        }
        let field = u.get(clock, "textField")?;
        let box_ = u.send(field, "getBounds", &[this])?;
        let k = Number((u.number(u.get(box_, "width")?)) / (u.number(u.get(field, "width")?)));
        let wide =
            Number((u.number(u.plus(u.get(field, "textWidth")?, Number(4.0)))) * (u.number(k)));
        let align = u.coerce(
            u.get(u.send(field, "getTextFormat", &[])?, "align")?,
            Kind::String,
        );
        let x = Number(u.number(if u.equals(align, u.text("left")) {
            u.get(box_, "x")?
        } else {
            if u.equals(align, u.text("right")) {
                Number((u.number(u.get(box_, "right")?)) - (u.number(wide)))
            } else {
                u.plus(
                    u.get(box_, "x")?,
                    Number(((u.number(u.get(box_, "width")?)) - (u.number(wide))) / (2.0)),
                )
            }
        }));
        u.construct(
            u.class("Rectangle")?,
            &[
                x,
                u.get(box_, "y")?,
                wide,
                Number(
                    (u.number(u.plus(
                        Number(2.0),
                        u.get(u.send(field, "getLineMetrics", &[Number(0.0)])?, "ascent")?,
                    ))) * (u.number(k)),
                ),
            ],
        )
    }

    fn draw_pip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let s = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));

        let held = Flag(u.equals(u.get(s, "artefact")?, Number(2.0)));
        let scale = Number(u.number(if u.truth(u.get(s, "viewerCarries")?) {
            u.get(u.class("survarium.modes.ArtefactHuntRow")?, "OWN_CARRY")?
        } else {
            Number(1.0)
        }));
        if !u.equals(scale, u.get(this, "_pipScale")?) {
            u.set(
                u.get(this, "_pip")?,
                "scaleX",
                u.set(u.get(this, "_pip")?, "scaleY", scale)?,
            )?;
            u.set(this, "_pipScale", scale)?;
        }
        let fill = Number(f64::from(u.int(if u.truth(held) {
            u.send(
                u.class("survarium.modes.ArtefactHuntLook")?,
                "teamColour",
                &[u.get(s, "carrierTeam")?, s],
            )?
        } else {
            u.get(u.class("survarium.modes.ArtefactHuntLook")?, "NOBODY")?
        }) as u32));
        let alpha = Number(u.number(if u.equals(u.get(s, "artefact")?, Number(0.0)) {
            Number(0.5)
        } else {
            Number(0.9)
        }));
        let part = Number(u.number(
            if (u.equals(u.get(s, "artefact")?, Number(1.0)))
                && (u.compare(u.get(s, "phaseWhole")?, Number(0.0), Comparison::Greater))
            {
                Number(
                    (u.number(u.send(s, "phaseLeftAt", &[now])?))
                        / (u.number(u.get(s, "phaseWhole")?)),
                )
            } else {
                Number(0.0)
            },
        ));
        let bright = Flag(!u.equals(u.get(s, "artefact")?, Number(0.0)));
        if (((u.equals(fill, u.get(this, "_pipFill")?))
            && (u.equals(alpha, u.get(this, "_pipAlpha")?)))
            && (u.equals(part, u.get(this, "_pipPart")?)))
            && (u.equals(bright, u.get(this, "_pipBright")?))
        {
            return Ok(Undefined);
        }
        let g = u.path(this, &["_pip", "graphics"])?;
        u.send(g, "clear", &[])?;
        u.send(
            u.class("survarium.modes.ArtefactHuntLook")?,
            "drawPip",
            &[g, fill, alpha, part],
        )?;
        u.send(
            u.class("survarium.modes.ArtefactHuntLook")?,
            "drawOrb",
            &[
                g,
                Number(
                    (u.number(u.get(u.class("survarium.modes.ArtefactHuntRow")?, "RADIUS")?))
                        * (0.62),
                ),
                bright,
            ],
        )?;
        u.set(this, "_pipFill", fill)?;
        u.set(this, "_pipAlpha", alpha)?;
        u.set(this, "_pipPart", part)?;
        u.set(this, "_pipBright", bright)?;
        Ok(Undefined)
    }

    fn caption(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let s = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));
        if u.truth(u.get(s, "viewerCarries")?) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_hud_artefact_hunt_carrying")],
                )?,
                Kind::String,
            ));
        }
        if (u.equals(u.get(s, "artefact")?, Number(1.0)))
            && (u.compare(u.get(s, "phaseWhole")?, Number(0.0), Comparison::Greater))
        {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.controls.ResearchUnits")?,
                    "timeText",
                    &[u.send(s, "phaseLeftAt", &[now])?],
                )?,
                Kind::String,
            ));
        }
        Ok(u.text(""))
    }

    fn caption_colour(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let s = Value::arg(args, 0);
        Ok(Number(f64::from(
            u.int(if u.truth(u.get(s, "viewerCarries")?) {
                Number(16049826.0)
            } else {
                Number(16777215.0)
            }) as u32,
        )))
    }

    fn banner(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let s = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));
        if u.truth(u.get(s, "restarting")?) {
            return Ok(u.coerce(
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_round_restart_in")],
                    )?,
                    u.text(" "),
                    u.send(
                        u.class("survarium.modes.ArtefactHuntLook")?,
                        "clock",
                        &[u.send(s, "phaseLeftAt", &[now])?],
                    )?,
                ]),
                Kind::String,
            ));
        }
        if u.truth(u.get(s, "frozen")?) {
            return Ok(u.coerce(
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_final_countdown")],
                    )?,
                    u.text(" "),
                    u.send(
                        u.class("survarium.modes.ArtefactHuntLook")?,
                        "clock",
                        &[u.send(s, "phaseLeftAt", &[now])?],
                    )?,
                ]),
                Kind::String,
            ));
        }
        Ok(u.text(""))
    }

    fn line(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let text = u.coerce(Value::arg(args, 1), Kind::String);
        let y = Number(u.number(Value::arg(args, 2)));

        if !u.equals(
            u.get(field, "visible")?,
            Flag(u.compare(u.get(text, "length")?, Number(0.0), Comparison::Greater)),
        ) {
            u.set(
                field,
                "visible",
                Flag(u.compare(u.get(text, "length")?, Number(0.0), Comparison::Greater)),
            )?;
        }
        if !u.equals(u.get(field, "text")?, text) {
            u.set(field, "text", text)?;
        }
        if !(u.truth(u.get(field, "visible")?)) {
            return Ok(Number(u.number(y)));
        }
        let x = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number((-(u.number(u.get(field, "width")?))) / (2.0))],
        )?));
        if !u.equals(u.get(field, "x")?, x) {
            u.set(field, "x", x)?;
        }
        if !u.equals(u.get(field, "y")?, u.send(u.class("Math")?, "round", &[y])?) {
            u.set(field, "y", u.send(u.class("Math")?, "round", &[y])?)?;
        }
        Ok(Number(u.number(
            u.plus(u.get(field, "y")?, u.get(field, "height")?),
        )))
    }

    fn get_content_bottom(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut field: Value;
        let mut bottom = Number(
            (u.number(u.plus(
                u.get(u.class("survarium.modes.ArtefactHuntRow")?, "RADIUS")?,
                u.get(u.class("survarium.modes.ArtefactHuntRow")?, "RING")?,
            ))) * (u.number(u.path(this, &["_pip", "scaleY"])?)),
        );
        {
            let iteration_values = u.get(this, "_lines")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                field = u.at(iteration_values, key_of)?;
                if u.truth(u.get(field, "visible")?) {
                    bottom = Number(u.number(u.send(
                        u.class("Math")?,
                        "max",
                        &[bottom, u.plus(u.get(field, "y")?, u.get(field, "height")?)],
                    )?));
                }
            }
        }
        Ok(Number(u.number(bottom)))
    }

    fn get_texts(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.record(&[
            (
                "wave",
                if u.truth(u.path(this, &["wave", "visible"])?) {
                    u.path(this, &["wave", "text"])?
                } else {
                    u.text("")
                },
            ),
            (
                "sudden",
                if u.truth(u.path(this, &["_sudden", "visible"])?) {
                    u.path(this, &["_sudden", "text"])?
                } else {
                    u.text("")
                },
            ),
            (
                "caption",
                if u.truth(u.path(this, &["_caption", "visible"])?) {
                    u.path(this, &["_caption", "text"])?
                } else {
                    u.text("")
                },
            ),
            (
                "banner",
                if u.truth(u.path(this, &["_banner", "visible"])?) {
                    u.path(this, &["_banner", "text"])?
                } else {
                    u.text("")
                },
            ),
        ]))
    }

    fn get_carry_scale(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["_pip", "scaleY"])?)))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RADIUS", Number(14.0))?;
        u.set(this, "RING", Number(4.0))?;
        u.set(
            this,
            "OWN_CARRY",
            u.get(u.class("survarium.controls.ResearchUnits")?, "INSIDE")?,
        )?;
        u.set(
            this,
            "TOP",
            u.plus(
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.plus(u.get(this, "RADIUS")?, u.get(this, "RING")?)))
                            * (u.number(u.get(this, "OWN_CARRY")?)),
                    )],
                )?,
                Number(4.0),
            ),
        )?;
        u.set(this, "GAP", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let caption_font = Value::arg(args, 0);
        let banner_font = Value::arg(args, 1);
        let clock = Value::arg(args, 2);
        u.set(this, "_pip", u.construct(u.class("Shape")?, &[])?)?;
        u.base_init(this, "survarium.controls.TopRow", &[])?;
        u.set(this, "_clock", clock)?;
        u.set(
            this,
            "wave",
            u.construct(
                u.class("survarium.modes.ArtefactHuntWave")?,
                &[caption_font],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "wave")?])?;
        u.send(this, "addChild", &[u.get(this, "_pip")?])?;
        u.set(
            this,
            "_caption",
            u.send(
                u.class("survarium.modes.ArtefactHuntLook")?,
                "text",
                &[caption_font, Number(16.0)],
            )?,
        )?;
        u.set(
            this,
            "_sudden",
            u.send(
                u.class("survarium.modes.ArtefactHuntLook")?,
                "text",
                &[caption_font, Number(16.0), Number(16758062.0)],
            )?,
        )?;
        u.set(
            this,
            "_banner",
            u.send(
                u.class("survarium.modes.ArtefactHuntLook")?,
                "text",
                &[banner_font, Number(18.0)],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "_sudden")?])?;
        u.send(this, "addChild", &[u.get(this, "_caption")?])?;
        u.send(this, "addChild", &[u.get(this, "_banner")?])?;
        u.set(
            this,
            "_lines",
            u.list(&[
                u.get(this, "_sudden")?,
                u.get(this, "_caption")?,
                u.get(this, "_banner")?,
            ]),
        )?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod artefact_hunt_state {
    use super::*;
    pub const ARTEFACT_HUNT_STATE: Panel = Panel {
        name: "survarium.modes.ArtefactHuntState",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("BEFORE_START", Kind::Int),
            Field("WAITING", Kind::Int),
            Field("SPAWNED", Kind::Int),
            Field("CARRIED", Kind::Int),
            Field("DROPPED", Kind::Int),
            Field("BROUGHT", Kind::Int),
            Field("FADE", Kind::Int),
            Field("COUNTDOWN", Kind::Int),
            Field("FINISHED", Kind::Int),
            Field("PHASES", Kind::Reference),
            Field("AFTER_NONE", Kind::Int),
            Field("AFTER_END", Kind::Int),
            Field("AFTER_ROUND", Kind::Int),
            Field("SUDDEN_OFF", Kind::Int),
            Field("SUDDEN_COMING", Kind::Int),
            Field("SUDDEN_ON", Kind::Int),
            Field("NOWHERE", Kind::Int),
            Field("LYING", Kind::Int),
            Field("HELD", Kind::Int),
            Field("NO_TEAM", Kind::Int),
            Field("VALUES", Kind::Int),
            Field("PLACES", Kind::Int),
            Method("parse", parse),
            Method("refusal", refusal),
        ],
        instance: &[
            Field("ownTeam", Kind::Int),
            Field("scores", Kind::Reference),
            Field("goal", Kind::Int),
            Field("phase", Kind::Int),
            Field("phaseLeft", Kind::Number),
            Field("phaseWhole", Kind::Number),
            Field("after", Kind::Int),
            Field("clockLeft", Kind::Number),
            Field("clockWhole", Kind::Number),
            Field("sudden", Kind::Int),
            Field("ownAlive", Kind::Int),
            Field("ownTotal", Kind::Int),
            Field("enemyAlive", Kind::Int),
            Field("enemyTotal", Kind::Int),
            Field("artefact", Kind::Int),
            Field("x", Kind::Number),
            Field("y", Kind::Number),
            Field("carrier", Kind::Int),
            Field("carrierTeam", Kind::Int),
            Field("viewerCarries", Kind::Boolean),
            Field("waveLeft", Kind::Number),
            Field("waveWhole", Kind::Number),
            Field("bases", Kind::Reference),
            Field("received", Kind::Int),
            Read("viewTeam", get_view_team),
            Method("isOwn", is_own),
            Read("ownScore", get_own_score),
            Read("enemyScore", get_enemy_score),
            Method("phaseLeftAt", phase_left_at),
            Method("phaseGoneAt", phase_gone_at),
            Read("waveComing", get_wave_coming),
            Method("waveLeftAt", wave_left_at),
            Read("restarting", get_restarting),
            Read("frozen", get_frozen),
            Read("suddenDeath", get_sudden_death),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn parse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));

        let why = u.coerce(u.send(this, "refusal", &[values])?, Kind::String);
        if !why.missing() {
            return Ok(Null);
        }
        let s = u.construct(u.class("survarium.modes.ArtefactHuntState")?, &[])?;
        u.set(s, "received", now)?;
        u.set(
            s,
            "ownTeam",
            Number(f64::from(u.int(u.at(values, Number(0.0))?))),
        )?;
        u.set(
            s,
            "scores",
            u.list(&[
                Number(f64::from(u.int(u.at(values, Number(1.0))?))),
                Number(f64::from(u.int(u.at(values, Number(2.0))?))),
            ]),
        )?;
        u.set(
            s,
            "goal",
            Number(f64::from(u.int(u.at(values, Number(3.0))?))),
        )?;
        u.set(
            s,
            "phase",
            Number(f64::from(u.int(u.at(values, Number(4.0))?))),
        )?;
        u.set(s, "phaseLeft", Number(u.number(u.at(values, Number(5.0))?)))?;
        u.set(
            s,
            "phaseWhole",
            Number(u.number(u.at(values, Number(6.0))?)),
        )?;
        u.set(
            s,
            "after",
            Number(f64::from(u.int(u.at(values, Number(7.0))?))),
        )?;
        u.set(s, "clockLeft", Number(u.number(u.at(values, Number(8.0))?)))?;
        u.set(
            s,
            "clockWhole",
            Number(u.number(u.at(values, Number(9.0))?)),
        )?;
        u.set(
            s,
            "sudden",
            Number(f64::from(u.int(u.at(values, Number(10.0))?))),
        )?;
        u.set(
            s,
            "ownAlive",
            Number(f64::from(u.int(u.at(values, Number(11.0))?))),
        )?;
        u.set(
            s,
            "ownTotal",
            Number(f64::from(u.int(u.at(values, Number(12.0))?))),
        )?;
        u.set(
            s,
            "enemyAlive",
            Number(f64::from(u.int(u.at(values, Number(13.0))?))),
        )?;
        u.set(
            s,
            "enemyTotal",
            Number(f64::from(u.int(u.at(values, Number(14.0))?))),
        )?;
        u.set(
            s,
            "artefact",
            Number(f64::from(u.int(u.at(values, Number(15.0))?))),
        )?;
        u.set(s, "x", Number(u.number(u.at(values, Number(16.0))?)))?;
        u.set(s, "y", Number(u.number(u.at(values, Number(17.0))?)))?;
        u.set(
            s,
            "carrier",
            if u.equals(
                Number(f64::from(u.int(u.at(values, Number(18.0))?))),
                Number(255.0),
            ) {
                Number(-1.0)
            } else {
                Number(f64::from(u.int(u.at(values, Number(18.0))?)))
            },
        )?;
        u.set(
            s,
            "carrierTeam",
            if u.equals(
                Number(f64::from(u.int(u.at(values, Number(19.0))?))),
                Number(2.0),
            ) {
                Number(-1.0)
            } else {
                Number(f64::from(u.int(u.at(values, Number(19.0))?)))
            },
        )?;
        u.set(
            s,
            "viewerCarries",
            Flag(!u.equals(
                Number(f64::from(u.int(u.at(values, Number(20.0))?))),
                Number(0.0),
            )),
        )?;
        u.set(s, "waveLeft", Number(u.number(u.at(values, Number(21.0))?)))?;
        u.set(
            s,
            "waveWhole",
            Number(u.number(u.at(values, Number(22.0))?)),
        )?;
        u.set(s, "bases", u.list(&[]))?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            Number(f64::from(u.int(u.at(values, Number(23.0))?))),
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                u.get(s, "bases")?,
                "push",
                &[u.record(&[
                    (
                        "team",
                        Number(f64::from(u.int(u.at(
                            values,
                            u.plus(u.get(this, "VALUES")?, Number((3.0) * (u.number(i)))),
                        )?))),
                    ),
                    (
                        "x",
                        Number(u.number(u.at(
                            values,
                            u.add(&[
                                u.get(this, "VALUES")?,
                                Number((3.0) * (u.number(i))),
                                Number(1.0),
                            ]),
                        )?)),
                    ),
                    (
                        "y",
                        Number(u.number(u.at(
                            values,
                            u.add(&[
                                u.get(this, "VALUES")?,
                                Number((3.0) * (u.number(i))),
                                Number(2.0),
                            ]),
                        )?)),
                    ),
                ])],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(s)
    }

    fn refusal(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let v = Value::arg(args, 0);

        let mut place: Value;

        if u.compare(
            u.get(v, "length")?,
            u.get(this, "VALUES")?,
            Comparison::Less,
        ) {
            return Ok(u.coerce(u.plus(u.get(v, "length")?, u.text(" values")), Kind::String));
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(v, "length")?, Comparison::Less) {
            u.iteration()?;
            place = Flag(u.truth({
                let test = {
                    let test = Flag(u.equals(i, Number(16.0)));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(i, Number(17.0)))
                    }
                };
                if u.truth(test) {
                    test
                } else {
                    {
                        let test =
                            Flag(u.compare(i, u.get(this, "VALUES")?, Comparison::GreaterEqual));
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(!u.equals(
                                Number(
                                    ((u.number(i)) - (u.number(u.get(this, "VALUES")?))) % (3.0),
                                ),
                                Number(0.0),
                            ))
                        }
                    }
                }
            }));
            if ((!(u.is(u.at(v, i)?, u.class("Number")?)))
                || (!(u.truth(u.builtin(Builtin::IsFinite, &[u.at(v, i)?])?))))
                || ((!(u.truth(place)))
                    && ((u.compare(u.at(v, i)?, Number(0.0), Comparison::Less))
                        || (!u.equals(
                            u.at(v, i)?,
                            u.send(u.class("Math")?, "floor", &[u.at(v, i)?])?,
                        ))))
            {
                return Ok(u.coerce(
                    u.add(&[u.text("#"), i, u.text(" not a number of the contract")]),
                    Kind::String,
                ));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if !(((u.equals(u.at(v, Number(0.0))?, Number(0.0)))
            || (u.equals(u.at(v, Number(0.0))?, Number(1.0))))
            || (u.equals(u.at(v, Number(0.0))?, u.get(this, "NO_TEAM")?)))
        {
            return Ok(u.text("own team"));
        }
        if ((u.compare(u.at(v, Number(3.0))?, Number(1.0), Comparison::Less))
            || (u.compare(
                u.at(v, Number(1.0))?,
                u.at(v, Number(3.0))?,
                Comparison::Greater,
            )))
            || (u.compare(
                u.at(v, Number(2.0))?,
                u.at(v, Number(3.0))?,
                Comparison::Greater,
            ))
        {
            return Ok(u.text("scores against the goal"));
        }
        if u.compare(
            u.send(
                u.get(this, "PHASES")?,
                "indexOf",
                &[Number(f64::from(u.int(u.at(v, Number(4.0))?)))],
            )?,
            Number(0.0),
            Comparison::Less,
        ) {
            return Ok(u.text("phase"));
        }
        if (u.compare(
            u.at(v, Number(7.0))?,
            u.get(this, "AFTER_ROUND")?,
            Comparison::Greater,
        )) || (!u.equals(
            Flag(!u.equals(u.at(v, Number(7.0))?, u.get(this, "AFTER_NONE")?)),
            Flag(u.equals(u.at(v, Number(4.0))?, u.get(this, "BROUGHT")?)),
        )) {
            return Ok(u.text("what follows the delivery"));
        }
        if (u.compare(
            u.at(v, Number(10.0))?,
            u.get(this, "SUDDEN_ON")?,
            Comparison::Greater,
        )) || ((u.equals(u.at(v, Number(10.0))?, u.get(this, "SUDDEN_COMING")?))
            && (!u.equals(u.at(v, Number(4.0))?, u.get(this, "BROUGHT")?)))
        {
            return Ok(u.text("sudden death"));
        }
        if u.compare(
            u.at(v, Number(15.0))?,
            u.get(this, "HELD")?,
            Comparison::Greater,
        ) {
            return Ok(u.text("artefact"));
        }
        let carried = Flag(u.equals(u.at(v, Number(15.0))?, u.get(this, "HELD")?));
        if ((!u.equals(
            carried,
            Flag(u.compare(
                u.at(v, Number(18.0))?,
                u.get(this, "PLACES")?,
                Comparison::Less,
            )),
        )) || (!u.equals(
            carried,
            Flag(u.compare(u.at(v, Number(19.0))?, Number(2.0), Comparison::Less)),
        ))) || ((!(u.truth(carried)))
            && ((!u.equals(u.at(v, Number(18.0))?, Number(255.0)))
                || (!u.equals(u.at(v, Number(19.0))?, Number(2.0)))))
        {
            return Ok(u.text("carrier"));
        }
        if (u.compare(u.at(v, Number(20.0))?, Number(1.0), Comparison::Greater))
            || ((u.equals(u.at(v, Number(20.0))?, Number(1.0))) && (!(u.truth(carried))))
        {
            return Ok(u.text("the viewer's carry"));
        }
        if (u.compare(
            u.at(v, Number(21.0))?,
            u.at(v, Number(22.0))?,
            Comparison::Greater,
        )) || (!u.equals(
            Flag(u.equals(u.at(v, Number(21.0))?, Number(0.0))),
            Flag(u.equals(u.at(v, Number(22.0))?, Number(0.0))),
        )) {
            return Ok(u.text("wave"));
        }
        if (u.compare(u.at(v, Number(23.0))?, Number(2.0), Comparison::Greater))
            || (u.compare(
                u.get(v, "length")?,
                u.plus(
                    u.get(this, "VALUES")?,
                    Number((3.0) * (u.number(u.at(v, Number(23.0))?))),
                ),
                Comparison::Less,
            ))
        {
            return Ok(u.text("bases"));
        }
        i = Number(0.0);
        while u.compare(i, u.at(v, Number(23.0))?, Comparison::Less) {
            u.iteration()?;
            if u.compare(
                u.at(
                    v,
                    u.plus(u.get(this, "VALUES")?, Number((3.0) * (u.number(i)))),
                )?,
                Number(1.0),
                Comparison::Greater,
            ) {
                return Ok(u.coerce(
                    u.add(&[u.text("base "), i, u.text("'s team")]),
                    Kind::String,
                ));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Null)
    }

    fn get_view_team(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            if u.equals(
                u.get(this, "ownTeam")?,
                u.get(u.class("survarium.modes.ArtefactHuntState")?, "NO_TEAM")?,
            ) {
                Number(0.0)
            } else {
                u.get(this, "ownTeam")?
            },
        ))))
    }

    fn is_own(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let team = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.equals(team, u.get(this, "viewTeam")?)))
    }

    fn get_own_score(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            u.at(u.get(this, "scores")?, u.get(this, "viewTeam")?)?,
        ))))
    }

    fn get_enemy_score(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.at(
            u.get(this, "scores")?,
            Number((1.0) - (u.number(u.get(this, "viewTeam")?))),
        )?))))
    }

    fn phase_left_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                Number(
                    (u.number(u.get(this, "phaseLeft")?))
                        - ((u.number(now)) - (u.number(u.get(this, "received")?))),
                ),
            ],
        )?)))
    }

    fn phase_gone_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                Number(
                    (u.number(u.get(this, "phaseWhole")?))
                        - (u.number(u.send(this, "phaseLeftAt", &[now])?)),
                ),
            ],
        )?)))
    }

    fn get_wave_coming(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.compare(
            u.get(this, "waveWhole")?,
            Number(0.0),
            Comparison::Greater,
        )))
    }

    fn wave_left_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut left = Number(
            (u.number(u.get(this, "waveLeft")?))
                - ((u.number(now)) - (u.number(u.get(this, "received")?))),
        );

        while (u.truth(u.get(this, "waveComing")?))
            && (u.compare(left, Number(0.0), Comparison::LessEqual))
        {
            u.iteration()?;
            left = Number(u.number(u.plus(left, u.get(this, "waveWhole")?)));
        }
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[Number(0.0), left],
        )?)))
    }

    fn get_restarting(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.equals(
                u.get(this, "phase")?,
                u.get(u.class("survarium.modes.ArtefactHuntState")?, "BROUGHT")?,
            ));
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.get(this, "after")?,
                    u.get(u.class("survarium.modes.ArtefactHuntState")?, "AFTER_ROUND")?,
                ))
            }
        })))
    }

    fn get_frozen(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.equals(
            u.get(this, "phase")?,
            u.get(u.class("survarium.modes.ArtefactHuntState")?, "COUNTDOWN")?,
        )))
    }

    fn get_sudden_death(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.equals(
            u.get(this, "sudden")?,
            u.get(u.class("survarium.modes.ArtefactHuntState")?, "SUDDEN_ON")?,
        )))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WAITING", Number(2.0))?;
        u.set(this, "SPAWNED", Number(3.0))?;
        u.set(this, "CARRIED", Number(4.0))?;
        u.set(this, "DROPPED", Number(5.0))?;
        u.set(this, "BROUGHT", Number(6.0))?;
        u.set(this, "FADE", Number(7.0))?;
        u.set(this, "COUNTDOWN", Number(8.0))?;
        u.set(this, "FINISHED", Number(10.0))?;
        u.set(
            this,
            "PHASES",
            u.list(&[
                u.get(this, "BEFORE_START")?,
                u.get(this, "WAITING")?,
                u.get(this, "SPAWNED")?,
                u.get(this, "CARRIED")?,
                u.get(this, "DROPPED")?,
                u.get(this, "BROUGHT")?,
                u.get(this, "FADE")?,
                u.get(this, "COUNTDOWN")?,
                u.get(this, "FINISHED")?,
            ]),
        )?;
        u.set(this, "AFTER_END", Number(1.0))?;
        u.set(this, "AFTER_ROUND", Number(2.0))?;
        u.set(this, "SUDDEN_COMING", Number(1.0))?;
        u.set(this, "SUDDEN_ON", Number(2.0))?;
        u.set(this, "LYING", Number(1.0))?;
        u.set(this, "HELD", Number(2.0))?;
        u.set(this, "NO_TEAM", Number(3.0))?;
        u.set(this, "VALUES", Number(24.0))?;
        u.set(this, "PLACES", Number(20.0))?;
        Ok(Undefined)
    }
}

pub mod artefact_hunt_wave {
    use super::*;
    pub const ARTEFACT_HUNT_WAVE: Panel = Panel {
        name: "survarium.modes.ArtefactHuntWave",
        base: "Sprite",
        interfaces: &[],
        shared: &[Field("SIZE", Kind::Number), Field("GAP", Kind::Number)],
        instance: &[
            Field("_number", Kind::Reference),
            Field("_room", Kind::Number),
            Read("room", get_room),
            Method("draw", draw),
            Read("text", get_text),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_room(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_room")?)))
    }

    fn draw(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let s = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));
        let clock = Value::arg(args, 2);

        let left = Number(u.number(if s.missing() {
            Number(0.0)
        } else {
            u.send(s, "waveLeftAt", &[now])?
        }));
        if !u.equals(u.get(this, "visible")?, {
            let test = Flag(u.compare(left, Number(0.0), Comparison::Greater));
            if !u.truth(test) {
                test
            } else {
                Flag(!clock.missing())
            }
        }) {
            u.set(this, "visible", {
                let test = Flag(u.compare(left, Number(0.0), Comparison::Greater));
                if !u.truth(test) {
                    test
                } else {
                    Flag(!clock.missing())
                }
            })?;
        }
        if !(u.truth(u.get(this, "visible")?)) {
            return Ok(Undefined);
        }
        let n = u.get(this, "_number")?;
        let text = u.coerce(
            u.string(u.send(
                u.class("Math")?,
                "ceil",
                &[Number((u.number(left)) / (1000.0))],
            )?),
            Kind::String,
        );
        if !u.equals(u.get(n, "text")?, text) {
            u.set(n, "text", text)?;
        }
        let x = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[u.plus(
                u.get(clock, "right")?,
                u.get(u.class("survarium.modes.ArtefactHuntWave")?, "GAP")?,
            )],
        )?));
        if !u.equals(u.get(n, "x")?, x) {
            u.set(n, "x", x)?;
        }
        let y = Number(u.number(u.send(
            u.class("Math")?,
            "round",
            &[Number(
                ((u.number(u.get(clock, "bottom")?)) - (2.0))
                    - (u.number(u.get(u.send(n, "getLineMetrics", &[Number(0.0)])?, "ascent")?)),
            )],
        )?));
        if !u.equals(u.get(n, "y")?, y) {
            u.set(n, "y", y)?;
        }
        Ok(Undefined)
    }

    fn get_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            if u.truth(u.get(this, "visible")?) {
                u.path(this, &["_number", "text"])?
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SIZE", Number(20.0))?;
        u.set(this, "GAP", Number(3.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let font = Value::arg(args, 0);
        u.base_init(this, "Sprite", &[])?;
        u.set(
            this,
            "_number",
            u.send(
                u.class("survarium.modes.ArtefactHuntLook")?,
                "text",
                &[
                    font,
                    u.get(u.class("survarium.modes.ArtefactHuntWave")?, "SIZE")?,
                ],
            )?,
        )?;
        u.set(u.get(this, "_number")?, "visible", Flag(true))?;
        u.set(u.get(this, "_number")?, "text", u.text("00"))?;
        u.set(
            this,
            "_room",
            u.plus(
                u.send(
                    u.class("Math")?,
                    "ceil",
                    &[u.path(this, &["_number", "width"])?],
                )?,
                u.get(u.class("survarium.modes.ArtefactHuntWave")?, "GAP")?,
            ),
        )?;
        u.send(this, "addChild", &[u.get(this, "_number")?])?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod catch_battery_row {
    use super::*;
    pub const CATCH_BATTERY_ROW: Panel = Panel {
        name: "survarium.modes.CatchBatteryRow",
        base: "survarium.controls.TopRow",
        interfaces: &[],
        shared: &[Field("GAP", Kind::Number)],
        instance: &[
            Field("_pips", Kind::Reference),
            Field("_times", Kind::Reference),
            Field("_drawn", Kind::Reference),
            Field("_font", Kind::Reference),
            Field("_state", Kind::Reference),
            Method("draw", draw),
            Method("clear", clear),
            Method("tick", tick),
            Read("contentBottom", get_content_bottom),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn draw(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut pip: Value;
        let mut time: Value;
        u.set(this, "_state", state)?;

        while u.compare(
            u.path(this, &["_pips", "length"])?,
            u.path(state, &["batteries", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            pip = u.construct(u.class("Sprite")?, &[])?;
            u.send(pip, "addChild", &[u.construct(u.class("Shape")?, &[])?])?;
            u.send(this, "addChild", &[pip])?;
            u.send(u.get(this, "_pips")?, "push", &[pip])?;
            u.send(u.get(this, "_drawn")?, "push", &[Number(f64::NAN)])?;
            time = u.send(
                u.class("survarium.modes.ArtefactHuntLook")?,
                "text",
                &[u.get(this, "_font")?, Number(16.0)],
            )?;
            u.send(this, "addChild", &[time])?;
            u.send(u.get(this, "_times")?, "push", &[time])?;
        }
        u.send(this, "tick", &[now])?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_state", Null)?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn tick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut pip: Value;
        let mut time: Value;
        let mut shown: Value;
        let mut timed: Value;
        let mut left: Value;
        let mut x: Value;
        let mut part: Value;
        let mut circle: Value;
        let mut text: Value;
        let mut y: Value;
        let s = u.get(this, "_state")?;
        let count = Number(f64::from(u.int(if s.missing() {
            Number(0.0)
        } else {
            u.path(s, &["batteries", "length"])?
        })));
        if !u.equals(
            u.get(this, "visible")?,
            Flag(u.compare(count, Number(0.0), Comparison::Greater)),
        ) {
            u.set(
                this,
                "visible",
                Flag(u.compare(count, Number(0.0), Comparison::Greater)),
            )?;
        }
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_pips", "length"])?, Comparison::Less) {
            u.iteration()?;
            pip = u.at(u.get(this, "_pips")?, i)?;
            time = u.at(u.get(this, "_times")?, i)?;
            shown = Flag(u.compare(i, count, Comparison::Less));
            if !u.equals(u.get(pip, "visible")?, shown) {
                u.set(pip, "visible", shown)?;
            }
            timed = Flag(u.truth({
                let test = shown;
                if !u.truth(test) {
                    test
                } else {
                    u.get(s, "returning")?
                }
            }));
            if !u.equals(u.get(time, "visible")?, timed) {
                u.set(time, "visible", timed)?;
            }
            if !(u.truth(shown)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            left =
                Number(u.number(u.send(s, "leftAt", &[u.at(u.get(s, "batteries")?, i)?, now])?));
            x = Number(((u.number(i)) - (((u.number(count)) - (1.0)) / (2.0))) * (48.0));
            if !u.equals(u.get(pip, "x")?, x) {
                u.set(pip, "x", x)?;
            }
            part = Number(u.number(if u.truth(u.get(s, "returning")?) {
                Number((u.number(left)) / (u.number(u.get(s, "returnWhole")?)))
            } else {
                Number(0.0)
            }));
            if !u.equals(part, u.at(u.get(this, "_drawn")?, i)?) {
                circle = u.cast(
                    u.send(pip, "getChildAt", &[Number(0.0)])?,
                    u.class("Shape")?,
                );
                u.send(u.get(circle, "graphics")?, "clear", &[])?;
                u.send(
                    u.class("survarium.modes.ArtefactHuntLook")?,
                    "drawPip",
                    &[
                        u.get(circle, "graphics")?,
                        u.get(u.class("survarium.modes.ArtefactHuntLook")?, "NOBODY")?,
                        Number(0.9),
                        part,
                    ],
                )?;
                u.send(
                    u.class("survarium.modes.ArtefactHuntLook")?,
                    "drawOrb",
                    &[
                        u.get(circle, "graphics")?,
                        Number((14.0) * (0.62)),
                        Flag(true),
                    ],
                )?;
                u.put(u.get(this, "_drawn")?, i, part)?;
            }
            if !(u.truth(timed)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            text = u.coerce(
                u.send(
                    u.class("survarium.controls.ResearchUnits")?,
                    "timeText",
                    &[left],
                )?,
                Kind::String,
            );
            if !u.equals(u.get(time, "text")?, text) {
                u.set(time, "text", text)?;
            }
            x = Number(u.number(u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (u.number(u.get(pip, "x")?)) - ((u.number(u.get(time, "width")?)) / (2.0)),
                )],
            )?));
            if !u.equals(u.get(time, "x")?, x) {
                u.set(time, "x", x)?;
            }
            y = Number(u.number(u.send(
                u.class("Math")?,
                "round",
                &[u.add(&[
                    Number(14.0),
                    Number(4.0),
                    u.get(u.class("survarium.modes.CatchBatteryRow")?, "GAP")?,
                ])],
            )?));
            if !u.equals(u.get(time, "y")?, y) {
                u.set(time, "y", y)?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn get_content_bottom(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut time: Value;
        let mut bottom = Number(u.number(if u.truth(u.get(this, "visible")?) {
            u.plus(Number(14.0), Number(4.0))
        } else {
            Number(0.0)
        }));
        {
            let iteration_values = u.get(this, "_times")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                time = u.at(iteration_values, key_of)?;
                if u.truth(u.get(time, "visible")?) {
                    bottom = Number(u.number(u.send(
                        u.class("Math")?,
                        "max",
                        &[bottom, u.plus(u.get(time, "y")?, u.get(time, "height")?)],
                    )?));
                }
            }
        }
        Ok(Number(u.number(bottom)))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GAP", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let font = Value::arg(args, 0);
        u.set(this, "_pips", u.list(&[]))?;
        u.set(this, "_times", u.list(&[]))?;
        u.set(this, "_drawn", u.list(&[]))?;
        u.base_init(this, "survarium.controls.TopRow", &[])?;
        u.set(this, "_font", font)?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod catch_battery_state {
    use super::*;
    pub const CATCH_BATTERY_STATE: Panel = Panel {
        name: "survarium.modes.CatchBatteryState",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("HEAD", Kind::Int),
            Field("MOST_BATTERIES", Kind::Int),
            Field("CARRIED", Kind::Int),
            Field("VALUES", Kind::Int),
            Field("PLACES", Kind::Int),
            Field("MOST_SECONDS", Kind::Int),
            Method("parse", parse),
            Method("refusal", refusal),
            Method("clock", clock),
        ],
        instance: &[
            Field("own", Kind::Int),
            Field("top", Kind::Int),
            Field("target", Kind::Int),
            Field("returnWhole", Kind::Number),
            Field("batteries", Kind::Reference),
            Field("carriers", Kind::Reference),
            Field("received", Kind::Int),
            Read("returning", get_returning),
            Method("leftAt", left_at),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn parse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut at: Value;
        let why = u.coerce(u.send(this, "refusal", &[values])?, Kind::String);
        if !why.missing() {
            return Ok(Null);
        }
        let s = u.construct(u.class("survarium.modes.CatchBatteryState")?, &[])?;
        u.set(s, "received", now)?;
        u.set(
            s,
            "own",
            Number(f64::from(u.int(u.at(values, Number(0.0))?))),
        )?;
        u.set(
            s,
            "top",
            Number(f64::from(u.int(u.at(values, Number(1.0))?))),
        )?;
        u.set(
            s,
            "target",
            Number(f64::from(u.int(u.at(values, Number(2.0))?))),
        )?;
        u.set(
            s,
            "returnWhole",
            Number(u.number(u.at(values, Number(4.0))?)),
        )?;
        u.set(s, "batteries", u.list(&[]))?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            Number(f64::from(u.int(u.at(values, Number(3.0))?))),
            Comparison::Less,
        ) {
            u.iteration()?;
            at = Number(f64::from(
                u.int(u.plus(u.get(this, "HEAD")?, Number((3.0) * (u.number(i))))),
            ));
            u.send(
                u.get(s, "batteries")?,
                "push",
                &[u.record(&[
                    ("x", Number(u.number(u.at(values, at)?))),
                    (
                        "y",
                        Number(u.number(u.at(values, u.plus(at, Number(1.0)))?)),
                    ),
                    (
                        "left",
                        Number(u.number(u.at(values, u.plus(at, Number(2.0)))?)),
                    ),
                ])],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(s, "carriers", u.list(&[]))?;
        i = Number(0.0);
        while u.compare(
            i,
            Number(f64::from(u.int(u.at(values, u.get(this, "CARRIED")?)?))),
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                u.get(s, "carriers")?,
                "push",
                &[Number(f64::from(u.int(u.at(
                    values,
                    u.add(&[u.get(this, "CARRIED")?, Number(1.0), i]),
                )?)))],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(s)
    }

    fn refusal(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);

        let mut held: Value;

        let mut at: Value;
        let mut left: Value;

        let mut place: Value;
        if (values.missing()) || (!u.equals(u.get(values, "length")?, u.get(this, "VALUES")?)) {
            return Ok(u.coerce(
                u.plus(
                    if values.missing() {
                        Number(0.0)
                    } else {
                        u.get(values, "length")?
                    },
                    u.text(" values"),
                ),
                Kind::String,
            ));
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(values, "length")?, Comparison::Less) {
            u.iteration()?;
            if !(u.truth(u.builtin(Builtin::IsFinite, &[Number(u.number(u.at(values, i)?))])?)) {
                return Ok(u.coerce(
                    u.add(&[u.text("value "), i, u.text(" is no number")]),
                    Kind::String,
                ));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let target = Number(u.number(u.at(values, Number(2.0))?));
        if ((u.compare(target, Number(1.0), Comparison::Less))
            || (u.compare(target, u.get(this, "MOST_SECONDS")?, Comparison::Greater)))
            || (!u.equals(target, u.send(u.class("Math")?, "floor", &[target])?))
        {
            return Ok(u.text("the target"));
        }
        {
            let iteration_values = u.list(&[
                Number(u.number(u.at(values, Number(0.0))?)),
                Number(u.number(u.at(values, Number(1.0))?)),
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                held = Number(u.number(u.at(iteration_values, key_of)?));
                if ((u.compare(held, Number(0.0), Comparison::Less))
                    || (u.compare(held, target, Comparison::Greater)))
                    || (!u.equals(held, u.send(u.class("Math")?, "floor", &[held])?))
                {
                    return Ok(u.text("a held time"));
                }
            }
        }
        if u.compare(
            Number(u.number(u.at(values, Number(0.0))?)),
            Number(u.number(u.at(values, Number(1.0))?)),
            Comparison::Greater,
        ) {
            return Ok(u.text("the own over the top"));
        }
        let count = Number(u.number(u.at(values, Number(3.0))?));
        if ((u.compare(count, Number(0.0), Comparison::Less))
            || (u.compare(count, u.get(this, "MOST_BATTERIES")?, Comparison::Greater)))
            || (!u.equals(count, u.send(u.class("Math")?, "floor", &[count])?))
        {
            return Ok(u.text("the batteries' count"));
        }
        let whole = Number(u.number(u.at(values, Number(4.0))?));
        if ((u.compare(whole, Number(0.0), Comparison::Less))
            || (u.compare(
                whole,
                Number((u.number(u.get(this, "MOST_SECONDS")?)) * (1000.0)),
                Comparison::Greater,
            )))
            || (!u.equals(whole, u.send(u.class("Math")?, "floor", &[whole])?))
        {
            return Ok(u.text("a return's whole time"));
        }
        i = Number(0.0);
        while u.compare(i, u.get(this, "MOST_BATTERIES")?, Comparison::Less) {
            u.iteration()?;
            at = Number(f64::from(
                u.int(u.plus(u.get(this, "HEAD")?, Number((3.0) * (u.number(i))))),
            ));
            left = Number(u.number(u.at(values, u.plus(at, Number(2.0)))?));
            if (u.compare(i, count, Comparison::GreaterEqual))
                && (((!u.equals(Number(u.number(u.at(values, at)?)), Number(0.0)))
                    || (!u.equals(
                        Number(u.number(u.at(values, u.plus(at, Number(1.0)))?)),
                        Number(0.0),
                    )))
                    || (!u.equals(left, Number(0.0))))
            {
                return Ok(u.coerce(
                    u.add(&[u.text("battery "), i, u.text(" past the count")]),
                    Kind::String,
                ));
            }
            if ((u.compare(left, Number(0.0), Comparison::Less))
                || (u.compare(left, whole, Comparison::Greater)))
                || (!u.equals(left, u.send(u.class("Math")?, "floor", &[left])?))
            {
                return Ok(u.coerce(
                    u.add(&[u.text("battery "), i, u.text("'s return")]),
                    Kind::String,
                ));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let carried = Number(u.number(u.at(values, u.get(this, "CARRIED")?)?));
        if ((u.compare(carried, Number(0.0), Comparison::Less))
            || (!u.equals(carried, u.send(u.class("Math")?, "floor", &[carried])?)))
            || (u.compare(
                u.plus(count, carried),
                u.get(this, "MOST_BATTERIES")?,
                Comparison::Greater,
            ))
        {
            return Ok(u.text("the carried count"));
        }
        let seen = u.record(&[]);
        i = Number(0.0);
        while u.compare(i, u.get(this, "MOST_BATTERIES")?, Comparison::Less) {
            u.iteration()?;
            place =
                Number(u.number(u.at(values, u.add(&[u.get(this, "CARRIED")?, Number(1.0), i]))?));
            if u.compare(i, carried, Comparison::GreaterEqual) {
                if !u.equals(place, Number(0.0)) {
                    return Ok(u.coerce(
                        u.add(&[u.text("carrier "), i, u.text(" past the count")]),
                        Kind::String,
                    ));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if (((u.compare(place, Number(0.0), Comparison::Less))
                || (u.compare(place, u.get(this, "PLACES")?, Comparison::GreaterEqual)))
                || (!u.equals(place, u.send(u.class("Math")?, "floor", &[place])?)))
                || (u.truth(u.at(seen, place)?))
            {
                return Ok(u.coerce(u.plus(u.text("carrier "), i), Kind::String));
            }
            u.put(seen, place, Flag(true))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Null)
    }

    fn get_returning(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.compare(
            u.get(this, "returnWhole")?,
            Number(0.0),
            Comparison::Greater,
        )))
    }

    fn left_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let battery = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                Number(
                    (u.number(u.get(battery, "left")?))
                        - ((u.number(now)) - (u.number(u.get(this, "received")?))),
                ),
            ],
        )?)))
    }

    fn clock(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let seconds = Number(f64::from(u.int(Value::arg(args, 0))));

        let s = Number(f64::from(u.int(Number((u.number(seconds)) % (60.0)))));
        Ok(u.coerce(
            u.add(&[
                Number(f64::from(u.int(Number((u.number(seconds)) / (60.0))))),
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
        u.set(this, "HEAD", Number(5.0))?;
        u.set(this, "MOST_BATTERIES", Number(3.0))?;
        u.set(
            this,
            "CARRIED",
            u.plus(
                u.get(this, "HEAD")?,
                Number((3.0) * (u.number(u.get(this, "MOST_BATTERIES")?))),
            ),
        )?;
        u.set(
            this,
            "VALUES",
            u.add(&[
                u.get(this, "CARRIED")?,
                Number(1.0),
                u.get(this, "MOST_BATTERIES")?,
            ]),
        )?;
        u.set(this, "PLACES", Number(20.0))?;
        u.set(this, "MOST_SECONDS", Number(3600.0))?;
        Ok(Undefined)
    }
}

pub mod faction_header {
    use super::*;
    pub const FACTION_HEADER: Panel = Panel {
        name: "survarium.modes.FactionHeader",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("BOX", Kind::Number),
            Field("TALLEST", Kind::Number),
            Field("GAP", Kind::Number),
            Field("SIZE", Kind::Int),
            Field("SMALLEST", Kind::Int),
        ],
        instance: &[
            Field("_emblem", Kind::Reference),
            Field("_name", Kind::Reference),
            Field("_faction", Kind::Int),
            Method("show", show),
            Method("fit", fit),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let faction = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(this, "visible", Flag(!u.equals(faction, Number(0.0))))?;
        if !(u.truth(u.get(this, "visible")?)) {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "_name")?,
            "text",
            u.send(u.class("survarium.modes.WarFaction")?, "name", &[faction])?,
        )?;
        if u.equals(faction, u.get(this, "_faction")?) {
            return Ok(Undefined);
        }
        if !u.path(this, &["_emblem", "bitmapData"])?.missing() {
            u.send(u.path(this, &["_emblem", "bitmapData"])?, "dispose", &[])?;
        }
        u.set(
            u.get(this, "_emblem")?,
            "bitmapData",
            u.send(u.class("survarium.modes.WarFaction")?, "emblem", &[faction])?,
        )?;
        u.set(u.get(this, "_emblem")?, "smoothing", Flag(true))?;
        u.set(
            u.get(this, "_emblem")?,
            "scaleX",
            u.set(
                u.get(this, "_emblem")?,
                "scaleY",
                Number(
                    (u.number(u.get(u.class("survarium.modes.FactionHeader")?, "BOX")?))
                        / (u.number(u.get(u.class("survarium.modes.FactionHeader")?, "TALLEST")?)),
                ),
            )?,
        )?;
        u.set(
            u.get(this, "_emblem")?,
            "x",
            Number(
                ((u.number(u.get(u.class("survarium.modes.FactionHeader")?, "BOX")?))
                    - (u.number(u.path(this, &["_emblem", "width"])?)))
                    / (2.0),
            ),
        )?;
        u.set(
            u.get(this, "_emblem")?,
            "y",
            Number(
                ((u.number(u.get(u.class("survarium.modes.FactionHeader")?, "BOX")?))
                    - (u.number(u.path(this, &["_emblem", "height"])?)))
                    / (2.0),
            ),
        )?;
        u.set(this, "_faction", faction)?;
        Ok(Undefined)
    }

    fn fit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let width = Number(u.number(Value::arg(args, 0)));

        let format = u.send(u.get(this, "_name")?, "getTextFormat", &[])?;
        let mut size = Number(f64::from(
            u.int(u.get(u.class("survarium.modes.FactionHeader")?, "SIZE")?),
        ));
        while u.compare(
            size,
            u.get(u.class("survarium.modes.FactionHeader")?, "SMALLEST")?,
            Comparison::GreaterEqual,
        ) {
            u.iteration()?;
            u.set(format, "size", size)?;
            u.send(u.get(this, "_name")?, "setTextFormat", &[format])?;
            if u.compare(
                u.plus(
                    u.path(this, &["_name", "x"])?,
                    u.path(this, &["_name", "width"])?,
                ),
                width,
                Comparison::LessEqual,
            ) {
                break;
            }
            size = Number(f64::from(u.int(Number((u.number(size)) - 1.0))));
        }
        u.set(
            u.get(this, "_name")?,
            "y",
            Number(
                ((u.number(u.get(u.class("survarium.modes.FactionHeader")?, "BOX")?))
                    - (u.number(u.path(this, &["_name", "height"])?)))
                    / (2.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "BOX", Number(30.0))?;
        u.set(this, "TALLEST", Number(69.0))?;
        u.set(this, "GAP", Number(8.0))?;
        u.set(this, "SIZE", Number(22.0))?;
        u.set(this, "SMALLEST", Number(12.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = Value::arg(args, 0);

        u.set(this, "_emblem", u.construct(u.class("Bitmap")?, &[])?)?;
        u.set(this, "_name", u.construct(u.class("TextField")?, &[])?)?;
        u.set(this, "_faction", Number(0.0))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", Flag(false))?,
        )?;
        u.send(this, "addChild", &[u.get(this, "_emblem")?])?;
        let format = if u.compare(u.get(source, "length")?, Number(0.0), Comparison::Greater) {
            u.send(source, "getTextFormat", &[])?
        } else {
            u.get(source, "defaultTextFormat")?
        };
        u.set(format, "align", u.text("left"))?;
        u.set(format, "color", Number(16777215.0))?;
        u.set(
            format,
            "size",
            u.get(u.class("survarium.modes.FactionHeader")?, "SIZE")?,
        )?;
        u.set(u.get(this, "_name")?, "defaultTextFormat", format)?;
        u.set(
            u.get(this, "_name")?,
            "embedFonts",
            u.get(source, "embedFonts")?,
        )?;
        u.set(
            u.get(this, "_name")?,
            "mouseEnabled",
            u.set(u.get(this, "_name")?, "selectable", Flag(false))?,
        )?;
        u.set(
            u.get(this, "_name")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(
            u.get(this, "_name")?,
            "x",
            u.plus(
                u.get(u.class("survarium.modes.FactionHeader")?, "BOX")?,
                u.get(u.class("survarium.modes.FactionHeader")?, "GAP")?,
            ),
        )?;
        u.send(this, "addChild", &[u.get(this, "_name")?])?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod ffa_progress {
    use super::*;
    pub const FFA_PROGRESS: Panel = Panel {
        name: "survarium.modes.FfaProgress",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_bar", Kind::Reference),
            Method("tell", tell),
            Method("show", show),
            Method("hide", hide),
            Method("draw", draw),
        ],
        start: None,
        create: None,
    };

    fn tell(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bar = Value::arg(args, 0);
        u.set(this, "_bar", bar)?;
        u.send(this, "draw", &[])?;
        Ok(Undefined)
    }

    fn hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_bar", Null)?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut name: Value;
        if u.get(this, "_bar")?.missing() {
            return Ok(Undefined);
        }
        {
            let iteration_values = u.list(&[
                u.text("team_1_score"),
                u.text("team_2_score"),
                u.text("team1Progress"),
                u.text("team2Progress"),
                u.text("team1LastPlayers"),
                u.text("team2LastPlayers"),
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if !u.at(u.get(this, "_bar")?, name)?.missing() {
                    u.set(u.at(u.get(this, "_bar")?, name)?, "visible", Flag(false))?;
                }
            }
        }
        Ok(Undefined)
    }
}

pub mod frozen_places {
    use super::*;
    pub const FROZEN_PLACES: Panel = Panel {
        name: "survarium.modes.FrozenPlaces",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("COLOR", Kind::Uint),
            Field("NONE", Kind::Reference),
            Method("tint", tint),
        ],
        instance: &[
            Field("_mask", Kind::Uint),
            Read("mask", get_mask),
            Method("has", has),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_mask(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_mask")?) as u32)))
    }

    fn has(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.compare(place, Number(0.0), Comparison::GreaterEqual));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(place, Number(32.0), Comparison::Less))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    Number(f64::from(
                        u.int(u.get(this, "_mask")?)
                            & u.int(Number(f64::from((1_i32).wrapping_shl(u.int(place) as u32)))),
                    )),
                    Number(0.0),
                ))
            }
        })))
    }

    fn tint(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let tint = u.construct(u.class("ColorTransform")?, &[])?;
        u.set(tint, "color", u.get(this, "COLOR")?)?;
        Ok(tint)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "COLOR", Number(6734591.0))?;
        u.set(
            this,
            "NONE",
            u.construct(u.class("survarium.modes.FrozenPlaces")?, &[Number(0.0)])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mask = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.base_init(this, "Object", &[])?;
        u.set(this, "_mask", mask)?;
        Ok(Undefined)
    }
}

pub mod mode_intro_text {
    use super::*;
    pub const MODE_INTRO_TEXT: Panel = Panel {
        name: "survarium.modes.ModeIntroText",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("START", Kind::Reference),
            Field("BY_GAME_TYPE", Kind::Reference),
            Method("ofGameType", of_game_type),
            Method("gameTypeNotices", game_type_notices),
            Method("chat", chat),
            Method("start", start),
            Method("ready", ready),
            Method("pregame", pregame),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn of_game_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let key = u.coerce(u.string(type_), Kind::String);
        Ok(u.coerce(
            if u.truth(u.send(u.get(this, "BY_GAME_TYPE")?, "hasOwnProperty", &[key])?) {
                u.at(u.get(this, "BY_GAME_TYPE")?, key)?
            } else {
                Null
            },
            Kind::String,
        ))
    }

    fn game_type_notices(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut mode: Value;
        let notices = u.list(&[]);
        {
            let iteration_values = u.get(this, "BY_GAME_TYPE")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                mode = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(notices, "push", &[mode])?;
            }
        }
        Ok(notices)
    }

    fn chat(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(u.coerce(
            if u.equals(mode, u.text("blackout")) {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_hud_blackout_intro")],
                )?
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn start(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(u.coerce(
            if (!mode.missing())
                && (u.truth(u.send(u.get(this, "START")?, "hasOwnProperty", &[mode])?))
            {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.at(u.get(this, "START")?, mode)?],
                )?
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn ready(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);

        let text = u.coerce(u.send(this, "start", &[mode])?, Kind::String);
        Ok(Flag(u.truth({
            let test = Flag(!u.equals(text, u.text("")));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(u.send(text, "indexOf", &[u.text("#st_srp_")])?, Number(0.0)))
            }
        })))
    }

    fn pregame(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let label = Value::arg(args, 0);
        let mode = u.coerce(Value::arg(args, 1), Kind::String);
        let value = u.coerce(Value::arg(args, 2), Kind::String);

        u.set(
            label,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        let introduction = Flag(u.truth({
            let test = {
                let test = Flag(!mode.missing());
                if !u.truth(test) {
                    test
                } else {
                    u.send(this, "ready", &[mode])?
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(value, u.text("")))
            }
        }));
        u.set(label, "wordWrap", introduction)?;
        if u.truth(introduction) {
            u.set(label, "multiline", Flag(true))?;
            u.set(label, "width", Number(600.0))?;
        }
        u.set(
            label,
            "text",
            if u.truth(introduction) {
                u.add(&[u.send(this, "start", &[mode])?, u.text("\x0a"), value])
            } else {
                value
            },
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "START",
            u.record(&[
                ("blackout", u.text("st_srp_hud_blackout_start")),
                ("faction_wars", u.text("st_srp_hud_faction_wars_start")),
                ("freeze_tag", u.text("st_srp_hud_freeze_start")),
                ("catch_artifact", u.text("st_srp_hud_catch_artifact_start")),
            ]),
        )?;
        u.set(
            this,
            "BY_GAME_TYPE",
            u.record(&[
                ("12", u.text("freeze_tag")),
                ("19", u.text("catch_artifact")),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod mode_introduction {
    use super::*;
    pub const MODE_INTRODUCTION: Panel = Panel {
        name: "survarium.modes.ModeIntroduction",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("PREFIX", Kind::String),
            Field("CHANNEL", Kind::Uint),
            Field("DISPLAY_MS", Kind::Int),
        ],
        instance: &[
            Field("_state", Kind::Reference),
            Field("_show", Kind::Reference),
            Field("_reveal", Kind::Reference),
            Method("begin", begin),
            Method("reset", reset),
            Method("update", update),
            Method("receive", receive),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn begin(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(u.path(this, &["_state", "kind"])?, u.text("inactive")) {
            u.set(
                this,
                "_state",
                u.record(&[("kind", u.text("waiting")), ("mode", mode)]),
            )?;
        }
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_state", u.record(&[("kind", u.text("inactive"))]))?;
        u.send(this, "_reveal", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));
        let ready = Flag(u.truth(Value::arg(args, 1)));
        let send = Value::arg(args, 2);
        let nonce: Value;
        if (u.equals(u.path(this, &["_state", "kind"])?, u.text("showing")))
            && (u.compare(
                Number(f64::from(u.int(Number(
                    (u.number(now)) - (u.number(u.path(this, &["_state", "until"])?)),
                )))),
                Number(0.0),
                Comparison::GreaterEqual,
            ))
        {
            u.set(this, "_state", u.record(&[("kind", u.text("finished"))]))?;
            u.send(this, "_reveal", &[Flag(false)])?;
        }
        if (!(u.truth(ready))) || (send.missing()) {
            return Ok(Undefined);
        }
        if u.equals(u.path(this, &["_state", "kind"])?, u.text("waiting")) {
            nonce = u.coerce(
                u.plus(
                    u.send(
                        u.get(u.construct(u.class("Date")?, &[])?, "time")?,
                        "toString",
                        &[Number(16.0)],
                    )?,
                    u.send(
                        Number(f64::from(u.int(Number(
                            (u.number(u.send(u.class("Math")?, "random", &[])?))
                                * (u.number(u.get(u.class("uint")?, "MAX_VALUE")?)),
                        )) as u32)),
                        "toString",
                        &[Number(16.0)],
                    )?,
                ),
                Kind::String,
            );
            u.set(
                this,
                "_state",
                u.record(&[
                    ("kind", u.text("requesting")),
                    (
                        "request",
                        u.add(&[
                            u.get(u.class("survarium.modes.ModeIntroduction")?, "PREFIX")?,
                            u.path(this, &["_state", "mode"])?,
                            u.text(":"),
                            nonce,
                        ]),
                    ),
                    ("mode", u.path(this, &["_state", "mode"])?),
                    ("next", now),
                ]),
            )?;
        }
        if (u.equals(u.path(this, &["_state", "kind"])?, u.text("requesting")))
            && (u.compare(
                Number(f64::from(u.int(Number(
                    (u.number(now)) - (u.number(u.path(this, &["_state", "next"])?)),
                )))),
                Number(0.0),
                Comparison::GreaterEqual,
            ))
        {
            u.set(u.get(this, "_state")?, "next", u.plus(now, Number(2000.0)))?;
            u.call(
                send,
                &[
                    u.record(&[("text", u.path(this, &["_state", "request"])?)]),
                    u.get(u.class("survarium.modes.ModeIntroduction")?, "CHANNEL")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn receive(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));
        let mode: Value;
        if (!u.equals(
            u.get(value, "type")?,
            u.get(u.class("survarium.modes.ModeIntroduction")?, "CHANNEL")?,
        )) || (!u.equals(
            u.send(
                u.string(u.get(value, "text")?),
                "indexOf",
                &[u.get(u.class("survarium.modes.ModeIntroduction")?, "PREFIX")?],
            )?,
            Number(0.0),
        )) {
            return Ok(Flag(false));
        }
        if (u.equals(u.path(this, &["_state", "kind"])?, u.text("requesting")))
            && (u.equals(u.get(value, "name")?, u.text("System")))
        {
            if u.equals(
                u.get(value, "text")?,
                u.plus(u.path(this, &["_state", "request"])?, u.text(":show")),
            ) {
                mode = u.coerce(u.path(this, &["_state", "mode"])?, Kind::String);
                u.set(
                    this,
                    "_state",
                    u.record(&[
                        ("kind", u.text("showing")),
                        (
                            "until",
                            u.plus(
                                now,
                                u.get(u.class("survarium.modes.ModeIntroduction")?, "DISPLAY_MS")?,
                            ),
                        ),
                    ]),
                )?;
                u.send(this, "_show", &[mode])?;
                u.send(this, "_reveal", &[Flag(true)])?;
            } else if u.equals(
                u.get(value, "text")?,
                u.plus(u.path(this, &["_state", "request"])?, u.text(":done")),
            ) {
                u.set(this, "_state", u.record(&[("kind", u.text("finished"))]))?;
            }
        }
        Ok(Flag(true))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PREFIX", u.text("#mode-intro:"))?;
        u.set(this, "CHANNEL", Number(10.0))?;
        u.set(this, "DISPLAY_MS", Number(20000.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let show = Value::arg(args, 0);
        let reveal = Value::arg(args, 1);
        u.set(this, "_state", u.record(&[("kind", u.text("inactive"))]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "_show", show)?;
        u.set(this, "_reveal", reveal)?;
        Ok(Undefined)
    }
}

pub mod mode_notice {
    use super::*;
    pub const MODE_NOTICE: Panel = Panel {
        name: "survarium.modes.ModeNotice",
        base: "Sprite",
        interfaces: &[],
        shared: &[Method("displayMs", display_ms)],
        instance: &[
            Field("_state", Kind::Reference),
            Field("_word", Kind::String),
            Field("label", Kind::Reference),
            Field("layoutData", Kind::Reference),
            Method("begin", begin),
            Method("reset", reset),
            Method("tell", tell),
            Method("stop", stop),
            Method("cancel", cancel),
            Method("update", update),
            Read("shown", get_shown),
            Method("place", place),
        ],
        start: None,
        create: Some(build),
    };

    fn display_ms(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Number(f64::from(u.int(
            if u.equals(mode, u.text("freeze_tag")) {
                Number(20000.0)
            } else {
                Number(10000.0)
            },
        ))))
    }

    fn begin(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(u.path(this, &["_state", "kind"])?, u.text("inactive")) {
            u.set(
                this,
                "_state",
                u.record(&[("kind", u.text("waiting")), ("mode", mode)]),
            )?;
        }
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_word", u.text("unknown"))?;
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn tell(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let shown = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "_word")?, u.text("unknown")) {
            u.set(
                this,
                "_word",
                if u.truth(shown) {
                    u.text("shown")
                } else {
                    u.text("skipped")
                },
            )?;
        }
        Ok(Undefined)
    }

    fn stop(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_state", u.record(&[("kind", u.text("inactive"))]))?;
        u.set(u.get(this, "label")?, "text", u.text(""))?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn cancel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(u.path(this, &["_state", "mode"])?, mode) {
            u.send(this, "stop", &[])?;
        }
        Ok(Undefined)
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));
        let ready = Flag(u.truth(Value::arg(args, 1)));
        let countdown = Flag(u.truth(Value::arg(args, 2)));
        if (((u.equals(u.path(this, &["_state", "kind"])?, u.text("waiting"))) && (u.truth(ready)))
            && (u.equals(u.get(this, "_word")?, u.text("shown"))))
            && (u.truth(u.send(
                u.class("survarium.modes.ModeIntroText")?,
                "ready",
                &[u.path(this, &["_state", "mode"])?],
            )?))
        {
            u.set(
                u.get(this, "label")?,
                "text",
                u.send(
                    u.class("survarium.modes.ModeIntroText")?,
                    "start",
                    &[u.path(this, &["_state", "mode"])?],
                )?,
            )?;
            u.set(
                this,
                "_state",
                if u.truth(countdown) {
                    u.record(&[
                        ("kind", u.text("countdown")),
                        ("mode", u.path(this, &["_state", "mode"])?),
                    ])
                } else {
                    u.record(&[
                        ("kind", u.text("showing")),
                        ("mode", u.path(this, &["_state", "mode"])?),
                        (
                            "until",
                            u.plus(
                                now,
                                u.send(
                                    u.class("survarium.modes.ModeNotice")?,
                                    "displayMs",
                                    &[u.path(this, &["_state", "mode"])?],
                                )?,
                            ),
                        ),
                    ])
                },
            )?;
            u.set(this, "visible", Flag(true))?;
        }
        if (u.equals(u.path(this, &["_state", "kind"])?, u.text("countdown")))
            && (!(u.truth(countdown)))
        {
            u.set(
                this,
                "_state",
                u.record(&[
                    ("kind", u.text("showing")),
                    ("mode", u.path(this, &["_state", "mode"])?),
                    (
                        "until",
                        u.plus(
                            now,
                            u.send(
                                u.class("survarium.modes.ModeNotice")?,
                                "displayMs",
                                &[u.path(this, &["_state", "mode"])?],
                            )?,
                        ),
                    ),
                ]),
            )?;
        }
        if (u.equals(u.path(this, &["_state", "kind"])?, u.text("showing")))
            && (u.compare(
                Number(f64::from(u.int(Number(
                    (u.number(now)) - (u.number(u.path(this, &["_state", "until"])?)),
                )))),
                Number(0.0),
                Comparison::GreaterEqual,
            ))
        {
            u.set(
                this,
                "_state",
                u.record(&[
                    ("kind", u.text("finished")),
                    ("mode", u.path(this, &["_state", "mode"])?),
                ]),
            )?;
            u.set(this, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn get_shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.equals(u.path(this, &["_state", "kind"])?, u.text("countdown")));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.path(this, &["_state", "kind"])?, u.text("showing")))
            }
        })))
    }

    fn place(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let screen_width = Number(u.number(Value::arg(args, 0)));
        let timer_bottom = Number(u.number(Value::arg(args, 1)));
        u.set(
            u.get(this, "label")?,
            "width",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    Number(600.0),
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[Number(200.0), Number((u.number(screen_width)) - (40.0))],
                    )?,
                ],
            )?,
        )?;
        u.set(
            this,
            "x",
            Number(
                ((u.number(screen_width)) - (u.number(u.path(this, &["label", "width"])?))) / (2.0),
            ),
        )?;
        u.set(
            this,
            "y",
            u.send(
                u.class("Math")?,
                "max",
                &[Number(65.0), u.plus(timer_bottom, Number(12.0))],
            )?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = Value::arg(args, 0);

        u.set(this, "_state", u.record(&[("kind", u.text("inactive"))]))?;
        u.set(this, "_word", u.text("unknown"))?;
        u.set(this, "label", u.construct(u.class("TextField")?, &[])?)?;
        u.base_init(this, "Sprite", &[])?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", Flag(false))?,
        )?;
        u.set(
            u.get(this, "label")?,
            "mouseEnabled",
            u.set(u.get(this, "label")?, "selectable", Flag(false))?,
        )?;
        let format = if u.compare(u.get(source, "length")?, Number(0.0), Comparison::Greater) {
            u.send(source, "getTextFormat", &[])?
        } else {
            u.get(source, "defaultTextFormat")?
        };
        u.set(format, "size", Number(18.0))?;
        u.set(format, "color", Number(16777215.0))?;
        u.set(format, "align", u.text("center"))?;
        u.set(u.get(this, "label")?, "defaultTextFormat", format)?;
        u.set(
            u.get(this, "label")?,
            "embedFonts",
            u.get(source, "embedFonts")?,
        )?;
        u.set(
            u.get(this, "label")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
        )?;
        u.set(
            u.get(this, "label")?,
            "multiline",
            u.set(u.get(this, "label")?, "wordWrap", Flag(true))?,
        )?;
        u.set(u.get(this, "label")?, "width", Number(600.0))?;
        u.set(
            u.get(this, "label")?,
            "filters",
            u.list(&[u.construct(
                u.class("DropShadowFilter")?,
                &[
                    Number(1.0),
                    Number(90.0),
                    Number(0.0),
                    Number(1.0),
                    Number(3.0),
                    Number(3.0),
                    Number(2.0),
                ],
            )?]),
        )?;
        u.send(this, "addChild", &[u.get(this, "label")?])?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod reveal_notice {
    use super::*;
    pub const REVEAL_NOTICE: Panel = Panel {
        name: "survarium.modes.RevealNotice",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("VIEWER", Kind::Uint),
            Field("TEAMMATE", Kind::Uint),
            Field("ENEMY", Kind::Uint),
            Field("NONE", Kind::Uint),
            Field("COUNTING", Kind::Uint),
            Field("REVEALED", Kind::Uint),
            Method("line", line),
        ],
        instance: &[
            Field("_phases", Kind::Reference),
            Field("text", Kind::String),
            Method("tell", tell),
            Method("reset", reset),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn tell(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let own = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let own_left = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let enemy = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let enemy_left = Number(f64::from(u.int(Value::arg(args, 3)) as u32));

        let mut who: Value;
        let mut left: Value;
        let mut phase: Value;
        let lines = u.list(&[]);
        let sides = u.list(&[u.list(&[own, own_left]), u.list(&[enemy, enemy_left])]);
        let mut i = Number(0.0);
        while u.compare(i, Number(2.0), Comparison::Less) {
            u.iteration()?;
            who = Number(f64::from(u.int(u.at(u.at(sides, i)?, Number(0.0))?) as u32));
            left = Number(f64::from(u.int(u.at(u.at(sides, i)?, Number(1.0))?) as u32));
            phase = Number(f64::from(u.int(
                if ((!u.equals(
                    who,
                    u.get(u.class("survarium.modes.RevealNotice")?, "VIEWER")?,
                )) && (!u.equals(
                    who,
                    u.get(u.class("survarium.modes.RevealNotice")?, "TEAMMATE")?,
                ))) && (!u.equals(
                    who,
                    u.get(u.class("survarium.modes.RevealNotice")?, "ENEMY")?,
                )) {
                    u.get(u.class("survarium.modes.RevealNotice")?, "NONE")?
                } else {
                    if u.compare(left, Number(0.0), Comparison::Greater) {
                        u.get(u.class("survarium.modes.RevealNotice")?, "COUNTING")?
                    } else {
                        u.get(u.class("survarium.modes.RevealNotice")?, "REVEALED")?
                    }
                },
            ) as u32));
            if (!u.equals(phase, u.at(u.get(this, "_phases")?, i)?))
                && (!u.equals(
                    phase,
                    u.get(u.class("survarium.modes.RevealNotice")?, "NONE")?,
                ))
            {
                u.send(
                    lines,
                    "push",
                    &[u.send(
                        u.class("survarium.modes.RevealNotice")?,
                        "line",
                        &[who, left],
                    )?],
                )?;
            }
            u.put(u.get(this, "_phases")?, i, phase)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            this,
            "text",
            if u.truth(u.get(lines, "length")?) {
                u.send(lines, "join", &[u.text("\x0a")])?
            } else {
                Null
            },
        )?;
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_phases",
            u.list(&[
                u.get(u.class("survarium.modes.RevealNotice")?, "NONE")?,
                u.get(u.class("survarium.modes.RevealNotice")?, "NONE")?,
            ]),
        )?;
        u.set(this, "text", Null)?;
        Ok(Undefined)
    }

    fn line(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let who = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let left = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        if u.compare(left, Number(0.0), Comparison::Greater) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "format",
                    &[
                        if u.equals(who, u.get(this, "VIEWER")?) {
                            u.text("st_srp_hud_freeze_reveal_self")
                        } else {
                            if u.equals(who, u.get(this, "TEAMMATE")?) {
                                u.text("st_srp_hud_freeze_reveal_teammate")
                            } else {
                                u.text("st_srp_hud_freeze_reveal_enemy")
                            }
                        },
                        u.string(u.send(
                            u.class("Math")?,
                            "max",
                            &[
                                Number(1.0),
                                u.send(
                                    u.class("Math")?,
                                    "round",
                                    &[Number((u.number(left)) / (1000.0))],
                                )?,
                            ],
                        )?),
                    ],
                )?,
                Kind::String,
            ));
        }
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[if u.equals(who, u.get(this, "VIEWER")?) {
                    u.text("st_srp_hud_freeze_revealed_self")
                } else {
                    if u.equals(who, u.get(this, "TEAMMATE")?) {
                        u.text("st_srp_hud_freeze_revealed_teammate")
                    } else {
                        u.text("st_srp_hud_freeze_revealed_enemy")
                    }
                }],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "VIEWER", Number(1.0))?;
        u.set(this, "TEAMMATE", Number(2.0))?;
        u.set(this, "ENEMY", Number(3.0))?;
        u.set(this, "COUNTING", Number(1.0))?;
        u.set(this, "REVEALED", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_phases",
            u.list(&[
                u.get(u.class("survarium.modes.RevealNotice")?, "NONE")?,
                u.get(u.class("survarium.modes.RevealNotice")?, "NONE")?,
            ]),
        )?;
        u.base_init(this, "Object", &[])?;
        Ok(Undefined)
    }
}

pub mod revealed_places {
    use super::*;
    pub const REVEALED_PLACES: Panel = Panel {
        name: "survarium.modes.RevealedPlaces",
        base: "Object",
        interfaces: &[],
        shared: &[Field("COLOR", Kind::Uint), Field("NONE", Kind::Reference)],
        instance: &[
            Field("_mask", Kind::Uint),
            Read("mask", get_mask),
            Method("has", has),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_mask(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_mask")?) as u32)))
    }

    fn has(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let place = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.compare(place, Number(0.0), Comparison::GreaterEqual));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(place, Number(32.0), Comparison::Less))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    Number(f64::from(
                        u.int(u.get(this, "_mask")?)
                            & u.int(Number(f64::from((1_i32).wrapping_shl(u.int(place) as u32)))),
                    )),
                    Number(0.0),
                ))
            }
        })))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "COLOR", Number(16711680.0))?;
        u.set(
            this,
            "NONE",
            u.construct(u.class("survarium.modes.RevealedPlaces")?, &[Number(0.0)])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mask = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.base_init(this, "Object", &[])?;
        u.set(this, "_mask", mask)?;
        Ok(Undefined)
    }
}

pub mod round_fade {
    use super::*;
    pub const ROUND_FADE: Panel = Panel {
        name: "survarium.modes.RoundFade",
        base: "Shape",
        interfaces: &[],
        shared: &[
            Field("BACK", Kind::Number),
            Method("blackOf", black_of),
            Method("blackAt", black_at),
            Method("ease", ease),
        ],
        instance: &[
            Method("place", place),
            Method("update", update),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let width = Number(u.number(Value::arg(args, 0)));
        let height = Number(u.number(Value::arg(args, 1)));
        u.send(u.get(this, "graphics")?, "clear", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[Number(0.0), Number(1.0)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), width, height],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn black_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let phase = Number(f64::from(u.int(Value::arg(args, 0))));
        let gone = Number(u.number(Value::arg(args, 1)));
        let whole = Number(u.number(Value::arg(args, 2)));
        if u.equals(phase, Number(7.0)) {
            return Ok(Number(u.number(
                if u.compare(whole, Number(0.0), Comparison::Greater) {
                    u.send(
                        this,
                        "ease",
                        &[Number((u.number(gone)) / (u.number(whole)))],
                    )?
                } else {
                    Number(1.0)
                },
            )));
        }
        if u.equals(phase, Number(8.0)) {
            return Ok(Number(
                (1.0)
                    - (u.number(u.send(
                        this,
                        "ease",
                        &[Number((u.number(gone)) / (u.number(u.get(this, "BACK")?)))],
                    )?)),
            ));
        }
        Ok(Number(0.0))
    }

    fn black_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let s = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(Number(u.number(if s.missing() {
            Number(0.0)
        } else {
            u.send(
                this,
                "blackOf",
                &[
                    u.get(s, "phase")?,
                    u.send(s, "phaseGoneAt", &[now])?,
                    u.get(s, "phaseWhole")?,
                ],
            )?
        })))
    }

    fn ease(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut t = Number(u.number(Value::arg(args, 0)));
        t = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(u.class("Math")?, "min", &[Number(1.0), t])?,
            ],
        )?));
        Ok(Number(
            ((u.number(t)) * (u.number(t))) * ((3.0) - ((2.0) * (u.number(t)))),
        ))
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let s = Value::arg(args, 0);
        let now = Number(f64::from(u.int(Value::arg(args, 1))));
        u.send(
            this,
            "show",
            &[u.send(u.class("survarium.modes.RoundFade")?, "blackAt", &[s, now])?],
        )?;
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let black = Number(u.number(Value::arg(args, 0)));
        u.set(this, "alpha", black)?;
        u.set(
            this,
            "visible",
            Flag(u.compare(black, Number(0.0), Comparison::Greater)),
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "BACK", Number(500.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Shape", &[])?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod war_faction {
    use super::*;
    pub const WAR_FACTION: Panel = Panel {
        name: "survarium.modes.WarFaction",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("KEYS", Kind::Reference),
            Method("of", of),
            Method("ofKitName", of_kit_name),
            Method("name", name),
            Method("emblem", emblem),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Number(f64::from(u.int(
            if (u.compare(id, Number(1.0), Comparison::GreaterEqual))
                && (u.compare(id, Number(4.0), Comparison::LessEqual))
            {
                Number(f64::from(u.int(id)))
            } else {
                Number(0.0)
            },
        ))))
    }

    fn of_kit_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);

        let at = Number(f64::from(u.int(u.send(
            u.get(this, "KEYS")?,
            "indexOf",
            &[name],
        )?)));
        Ok(Number(f64::from(u.int(
            if u.compare(at, Number(0.0), Comparison::Greater) {
                at
            } else {
                Number(0.0)
            },
        ))))
    }

    fn name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let faction = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.at(u.get(this, "KEYS")?, faction)?],
            )?,
            Kind::String,
        ))
    }

    fn emblem(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let faction = Number(f64::from(u.int(Value::arg(args, 0))));
        {
            let case_value = faction;
            let choice = if case_value == Number(1.0) {
                0
            } else if case_value == Number(2.0) {
                1
            } else if case_value == Number(3.0) {
                2
            } else if case_value == Number(4.0) {
                3
            } else {
                4
            };
            if choice == 0 {
                return u.construct(u.class("FactionEmblemScavengers")?, &[]);
            }
            if choice <= 1 {
                return u.construct(u.class("FactionEmblemBlackMarket")?, &[]);
            }
            if choice <= 2 {
                return u.construct(u.class("FactionEmblemRenaissance")?, &[]);
            }
            if choice <= 3 {
                return u.construct(u.class("FactionEmblemBorder")?, &[]);
            }
            if choice <= 4 {
                return Ok(Null);
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "KEYS",
            u.list(&[
                Null,
                u.text("st_srp_hud_scavengers_faction"),
                u.text("st_srp_hud_black_market_faction"),
                u.text("st_srp_hud_renaissance_faction"),
                u.text("st_srp_hud_border_faction"),
            ]),
        )?;
        Ok(Undefined)
    }
}
