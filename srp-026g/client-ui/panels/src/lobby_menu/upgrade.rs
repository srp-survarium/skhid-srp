use super::*;

pub mod page_arrow {
    use super::*;
    pub const PAGE_ARROW: Panel = Panel {
        name: "survarium.upgrade.PageArrow",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[
            Field("WIDTH", Kind::Number),
            Field("HEIGHT", Kind::Number),
            Field("CAP", Kind::Number),
            Field("ARROW_HALF_WIDTH", Kind::Number),
            Field("ARROW_HALF_HEIGHT", Kind::Number),
            Field("ARROW_MIDDLE", Kind::Number),
            Field("SHADOW_OFFSET", Kind::Number),
            Field("SHADOW_ALPHA", Kind::Number),
            Field("ARROW_UP", Kind::Uint),
            Field("ARROW_OVER", Kind::Uint),
            Field("ARROW_DOWN", Kind::Uint),
            Field("ARROW_DISABLED", Kind::Uint),
            Field("HIT_ALPHA", Kind::Number),
            Field("_faces", Kind::Reference),
            Method("faces", faces),
            Method("arrowColour", arrow_colour),
        ],
        instance: &[
            Field("_face", Kind::Reference),
            Field("_glyph", Kind::Reference),
            Field("_right", Kind::Boolean),
            Field("_w", Kind::Number),
            Field("_h", Kind::Number),
            Field("_shown", Kind::String),
            Method("resizeArrow", resize_arrow),
            Write("pointRight", set_point_right),
            Method("setState", set_state),
            Method("show", show),
            Method("drawFace", draw_face),
            Method("drawGlyph", draw_glyph),
            Method("triangle", triangle),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn faces(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_faces")?)) {
            u.set(
                this,
                "_faces",
                u.record(&[
                    ("up", u.construct(u.class("button_normal_bitmap")?, &[])?),
                    ("over", u.construct(u.class("button_hover_bitmap")?, &[])?),
                    ("down", u.construct(u.class("button_click_bitmap")?, &[])?),
                    (
                        "disabled",
                        u.construct(u.class("button_disabled_bitmap")?, &[])?,
                    ),
                ]),
            )?;
        }
        u.get(this, "_faces")
    }

    fn arrow_colour(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let face = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Number(f64::from(u.int(if u.equals(face, u.text("over")) {
            u.get(this, "ARROW_OVER")?
        } else {
            if u.equals(face, u.text("down")) {
                u.get(this, "ARROW_DOWN")?
            } else {
                if u.equals(face, u.text("disabled")) {
                    u.get(this, "ARROW_DISABLED")?
                } else {
                    u.get(this, "ARROW_UP")?
                }
            }
        }) as u32)))
    }

    fn resize_arrow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(u.number(Value::arg(args, 0)));
        let h = Number(u.number(Value::arg(args, 1)));
        u.set(this, "_w", w)?;
        u.set(this, "_h", h)?;
        u.set(this, "_originalWidth", u.set(this, "_width", w)?)?;
        u.set(this, "_originalHeight", u.set(this, "_height", h)?)?;
        u.set(this, "_shown", Null)?;
        u.send(this, "show", &[u.get(this, "_state")?])?;
        Ok(Undefined)
    }

    fn set_point_right(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_right", value)?;
        u.set(this, "_shown", Null)?;
        u.send(this, "show", &[u.get(this, "_state")?])?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_send(this, "survarium.buttons.ButtonClick", "setState", &[state])?;
        if u.truth(u.get(this, "_face")?) {
            u.send(this, "show", &[state])?;
        }
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);

        let frames = if u.truth(u.get(this, "_stateMap")?) {
            u.cast(u.at(u.get(this, "_stateMap")?, state)?, u.class("Array")?)
        } else {
            Null
        };
        let mut face = u.coerce(
            if (u.truth(frames))
                && (u.compare(u.get(frames, "length")?, Number(0.0), Comparison::Greater))
            {
                u.string(u.at(frames, Number(0.0))?)
            } else {
                u.text("up")
            },
            Kind::String,
        );
        if !(u.has(
            face,
            u.send(u.class("survarium.upgrade.PageArrow")?, "faces", &[])?,
        )) {
            face = u.text("up");
        }
        if u.equals(face, u.get(this, "_shown")?) {
            return Ok(Undefined);
        }
        u.set(this, "_shown", face)?;
        u.send(
            this,
            "drawFace",
            &[u.cast(
                u.at(
                    u.send(u.class("survarium.upgrade.PageArrow")?, "faces", &[])?,
                    face,
                )?,
                u.class("BitmapData")?,
            )],
        )?;
        u.send(
            this,
            "drawGlyph",
            &[u.send(
                u.class("survarium.upgrade.PageArrow")?,
                "arrowColour",
                &[face],
            )?],
        )?;
        Ok(Undefined)
    }

    fn draw_face(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let art = Value::arg(args, 0);

        let scale = Number((u.number(u.get(this, "_h")?)) / (u.number(u.get(art, "height")?)));
        let cap = Number(
            (u.number(u.get(u.class("survarium.upgrade.PageArrow")?, "CAP")?)) * (u.number(scale)),
        );
        let stretch = Number(
            ((u.number(u.get(this, "_w")?)) - ((2.0) * (u.number(cap))))
                / ((u.number(u.get(art, "width")?))
                    - ((2.0) * (u.number(u.get(u.class("survarium.upgrade.PageArrow")?, "CAP")?)))),
        );
        u.send(u.path(this, &["_face", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["_face", "graphics"])?,
            "beginFill",
            &[
                Number(0.0),
                u.get(u.class("survarium.upgrade.PageArrow")?, "HIT_ALPHA")?,
            ],
        )?;
        u.send(
            u.path(this, &["_face", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(this, "_w")?,
                u.get(this, "_h")?,
            ],
        )?;
        u.send(u.path(this, &["_face", "graphics"])?, "endFill", &[])?;
        u.send(
            u.path(this, &["_face", "graphics"])?,
            "beginBitmapFill",
            &[
                art,
                u.construct(
                    u.class("Matrix")?,
                    &[
                        scale,
                        Number(0.0),
                        Number(0.0),
                        scale,
                        Number(0.0),
                        Number(0.0),
                    ],
                )?,
                Flag(false),
                Flag(true),
            ],
        )?;
        u.send(
            u.path(this, &["_face", "graphics"])?,
            "drawRect",
            &[Number(0.0), Number(0.0), cap, u.get(this, "_h")?],
        )?;
        u.send(u.path(this, &["_face", "graphics"])?, "endFill", &[])?;
        u.send(
            u.path(this, &["_face", "graphics"])?,
            "beginBitmapFill",
            &[
                art,
                u.construct(
                    u.class("Matrix")?,
                    &[
                        stretch,
                        Number(0.0),
                        Number(0.0),
                        scale,
                        Number(
                            (u.number(cap))
                                - ((u.number(
                                    u.get(u.class("survarium.upgrade.PageArrow")?, "CAP")?,
                                )) * (u.number(stretch))),
                        ),
                        Number(0.0),
                    ],
                )?,
                Flag(false),
                Flag(true),
            ],
        )?;
        u.send(
            u.path(this, &["_face", "graphics"])?,
            "drawRect",
            &[
                cap,
                Number(0.0),
                Number((u.number(u.get(this, "_w")?)) - ((2.0) * (u.number(cap)))),
                u.get(this, "_h")?,
            ],
        )?;
        u.send(u.path(this, &["_face", "graphics"])?, "endFill", &[])?;
        u.send(
            u.path(this, &["_face", "graphics"])?,
            "beginBitmapFill",
            &[
                art,
                u.construct(
                    u.class("Matrix")?,
                    &[
                        scale,
                        Number(0.0),
                        Number(0.0),
                        scale,
                        Number(
                            ((u.number(u.get(this, "_w")?)) - (u.number(cap)))
                                - (((u.number(u.get(art, "width")?))
                                    - (u.number(
                                        u.get(u.class("survarium.upgrade.PageArrow")?, "CAP")?,
                                    )))
                                    * (u.number(scale))),
                        ),
                        Number(0.0),
                    ],
                )?,
                Flag(false),
                Flag(true),
            ],
        )?;
        u.send(
            u.path(this, &["_face", "graphics"])?,
            "drawRect",
            &[
                Number((u.number(u.get(this, "_w")?)) - (u.number(cap))),
                Number(0.0),
                cap,
                u.get(this, "_h")?,
            ],
        )?;
        u.send(u.path(this, &["_face", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn draw_glyph(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let colour = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let middle_x = Number((u.number(u.get(this, "_w")?)) / (2.0));
        let middle_y = Number(
            (u.number(u.get(this, "_h")?))
                * (u.number(u.get(u.class("survarium.upgrade.PageArrow")?, "ARROW_MIDDLE")?)),
        );
        u.send(u.path(this, &["_glyph", "graphics"])?, "clear", &[])?;
        u.send(
            this,
            "triangle",
            &[
                u.plus(
                    middle_x,
                    u.get(u.class("survarium.upgrade.PageArrow")?, "SHADOW_OFFSET")?,
                ),
                u.plus(
                    middle_y,
                    u.get(u.class("survarium.upgrade.PageArrow")?, "SHADOW_OFFSET")?,
                ),
                Number(0.0),
                u.get(u.class("survarium.upgrade.PageArrow")?, "SHADOW_ALPHA")?,
            ],
        )?;
        u.send(this, "triangle", &[middle_x, middle_y, colour, Number(1.0)])?;
        Ok(Undefined)
    }

    fn triangle(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let middle_x = Number(u.number(Value::arg(args, 0)));
        let middle_y = Number(u.number(Value::arg(args, 1)));
        let colour = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let alpha = Number(u.number(Value::arg(args, 3)));

        let direction = Number(u.number(if u.truth(u.get(this, "_right")?) {
            Number(1.0)
        } else {
            Number(-1.0)
        }));
        u.send(
            u.path(this, &["_glyph", "graphics"])?,
            "beginFill",
            &[colour, alpha],
        )?;
        u.send(
            u.path(this, &["_glyph", "graphics"])?,
            "moveTo",
            &[
                u.plus(
                    middle_x,
                    Number(
                        (u.number(
                            u.get(u.class("survarium.upgrade.PageArrow")?, "ARROW_HALF_WIDTH")?,
                        )) * (u.number(direction)),
                    ),
                ),
                middle_y,
            ],
        )?;
        u.send(
            u.path(this, &["_glyph", "graphics"])?,
            "lineTo",
            &[
                Number(
                    (u.number(middle_x))
                        - ((u.number(
                            u.get(u.class("survarium.upgrade.PageArrow")?, "ARROW_HALF_WIDTH")?,
                        )) * (u.number(direction))),
                ),
                Number(
                    (u.number(middle_y))
                        - (u.number(
                            u.get(u.class("survarium.upgrade.PageArrow")?, "ARROW_HALF_HEIGHT")?,
                        )),
                ),
            ],
        )?;
        u.send(
            u.path(this, &["_glyph", "graphics"])?,
            "lineTo",
            &[
                Number(
                    (u.number(middle_x))
                        - ((u.number(
                            u.get(u.class("survarium.upgrade.PageArrow")?, "ARROW_HALF_WIDTH")?,
                        )) * (u.number(direction))),
                ),
                u.plus(
                    middle_y,
                    u.get(u.class("survarium.upgrade.PageArrow")?, "ARROW_HALF_HEIGHT")?,
                ),
            ],
        )?;
        u.send(
            u.path(this, &["_glyph", "graphics"])?,
            "lineTo",
            &[
                u.plus(
                    middle_x,
                    Number(
                        (u.number(
                            u.get(u.class("survarium.upgrade.PageArrow")?, "ARROW_HALF_WIDTH")?,
                        )) * (u.number(direction)),
                    ),
                ),
                middle_y,
            ],
        )?;
        u.send(u.path(this, &["_glyph", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WIDTH", Number(21.0))?;
        u.set(this, "HEIGHT", Number(24.0))?;
        u.set(this, "CAP", Number(5.0))?;
        u.set(this, "ARROW_HALF_WIDTH", Number(3.0))?;
        u.set(this, "ARROW_HALF_HEIGHT", Number(5.0))?;
        u.set(this, "ARROW_MIDDLE", Number((17.0) / (36.0)))?;
        u.set(this, "SHADOW_OFFSET", Number(1.0))?;
        u.set(this, "SHADOW_ALPHA", Number(0.6))?;
        u.set(this, "ARROW_UP", Number(11845316.0))?;
        u.set(this, "ARROW_OVER", Number(15200750.0))?;
        u.set(this, "ARROW_DOWN", Number(9213853.0))?;
        u.set(this, "ARROW_DISABLED", Number(5595242.0))?;
        u.set(this, "HIT_ALPHA", Number(0.01))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_w",
            u.get(u.class("survarium.upgrade.PageArrow")?, "WIDTH")?,
        )?;
        u.set(
            this,
            "_h",
            u.get(u.class("survarium.upgrade.PageArrow")?, "HEIGHT")?,
        )?;
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "_face", u.construct(u.class("Shape")?, &[])?)?;
        u.set(this, "_glyph", u.construct(u.class("Shape")?, &[])?)?;
        u.send(this, "addChild", &[u.get(this, "_face")?])?;
        u.send(this, "addChild", &[u.get(this, "_glyph")?])?;
        u.send(this, "show", &[u.text("up")])?;
        u.set(
            this,
            "_originalWidth",
            u.set(
                this,
                "_width",
                u.get(u.class("survarium.upgrade.PageArrow")?, "WIDTH")?,
            )?,
        )?;
        u.set(
            this,
            "_originalHeight",
            u.set(
                this,
                "_height",
                u.get(u.class("survarium.upgrade.PageArrow")?, "HEIGHT")?,
            )?,
        )?;
        Ok(Undefined)
    }
}

pub mod preview_hint {
    use super::*;
    pub const PREVIEW_HINT: Panel = Panel {
        name: "survarium.upgrade.PreviewHint",
        base: "Sprite",
        interfaces: &[],
        shared: &[],
        instance: &[Field("caption", Kind::Reference), Method("place", place)],
        start: None,
        create: Some(build),
    };

    fn place(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let left = Number(u.number(Value::arg(args, 0)));
        let right = Number(u.number(Value::arg(args, 1)));
        let bottom = Number(u.number(Value::arg(args, 2)));
        u.set(
            u.get(this, "caption")?,
            "width",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    Number(660.0),
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(1.0),
                            Number(((u.number(right)) - (u.number(left))) - (42.0)),
                        ],
                    )?,
                ],
            )?,
        )?;
        u.send(
            u.class("survarium.upgrade.SightButton")?,
            "fit",
            &[
                u.get(this, "caption")?,
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_reticle_preview_hint")],
                )?,
                Number(14674157.0),
                Number(20.0),
            ],
        )?;
        u.set(
            u.get(this, "caption")?,
            "width",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    u.path(this, &["caption", "width"])?,
                    u.plus(
                        u.send(
                            u.class("Math")?,
                            "ceil",
                            &[u.path(this, &["caption", "textWidth"])?],
                        )?,
                        Number(10.0),
                    ),
                ],
            )?,
        )?;
        u.send(u.get(this, "graphics")?, "clear", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[Number(264461.0), Number(0.78)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.plus(u.path(this, &["caption", "width"])?, Number(16.0)),
                Number(44.0),
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.set(
            this,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (((u.number(u.plus(left, right)))
                        - (u.number(u.path(this, &["caption", "width"])?)))
                        - (16.0))
                        / (2.0),
                )],
            )?,
        )?;
        u.set(this, "y", Number((u.number(bottom)) - (119.0)))?;
        u.set(this, "visible", Flag(true))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Sprite", &[])?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", Flag(false))?,
        )?;
        u.set(
            this,
            "caption",
            u.send(
                u.class("survarium.upgrade.SightButton")?,
                "field",
                &[
                    this,
                    u.text("previewHint"),
                    Number(8.0),
                    Number(7.0),
                    Number(660.0),
                ],
            )?,
        )?;
        u.set(this, "visible", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod range_strip {
    use super::*;
    pub const RANGE_STRIP: Panel = Panel {
        name: "survarium.upgrade.RangeStrip",
        base: "Sprite",
        interfaces: &[],
        shared: &[Field("WIDTH", Kind::Int), Field("HEIGHT", Kind::Int)],
        instance: &[
            Field("picker", Kind::Reference),
            Field("goButton", Kind::Reference),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let round = Number(f64::from(u.int(Value::arg(args, 0))));
        let rounds = Number(f64::from(u.int(Value::arg(args, 1))));
        u.set(this, "visible", Flag(true))?;
        u.send(u.get(this, "picker")?, "show", &[round, rounds])?;
        u.set(
            u.get(this, "goButton")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_range_go")],
            )?,
        )?;
        u.set(u.get(this, "goButton")?, "enabled", Flag(true))?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WIDTH", Number(740.0))?;
        u.set(this, "HEIGHT", Number(56.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "visible", Flag(false))?;
        u.send(u.get(this, "graphics")?, "beginFill", &[Number(3424327.0)])?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.upgrade.RangeStrip")?, "WIDTH")?,
                u.get(u.class("survarium.upgrade.RangeStrip")?, "HEIGHT")?,
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.send(u.get(this, "graphics")?, "beginFill", &[Number(593684.0)])?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(2.0),
                Number(2.0),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.RangeStrip")?, "WIDTH")?)) - (4.0),
                ),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.RangeStrip")?, "HEIGHT")?)) - (4.0),
                ),
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.set(
            this,
            "picker",
            u.construct(
                u.class("survarium.upgrade.RoundPicker")?,
                &[u.text("range")],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "picker")?])?;
        u.set(
            this,
            "goButton",
            u.construct(
                u.class("survarium.upgrade.SightButton")?,
                &[Number(260.0), Number(38.0)],
            )?,
        )?;
        u.set(u.get(this, "goButton")?, "name", u.text("rangeGo"))?;
        u.set(u.get(this, "goButton")?, "x", Number(472.0))?;
        u.set(u.get(this, "goButton")?, "y", Number(8.0))?;
        u.send(this, "addChild", &[u.get(this, "goButton")?])?;
        Ok(Undefined)
    }
}

pub mod reticle_choice {
    use super::*;
    pub const RETICLE_CHOICE: Panel = Panel {
        name: "survarium.upgrade.ReticleChoice",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("PATTERN", Kind::Int),
            Field("SIZE", Kind::Int),
            Field("COLOUR", Kind::Int),
            Field("BRIGHTNESS", Kind::Int),
            Field("STEPPERS", Kind::Reference),
            Field("BRIGHTNESS_MAX", Kind::Int),
            Field("MAX_PATTERNS", Kind::Int),
            Field("MAX_SIZES", Kind::Int),
            Field("MAX_COLOURS", Kind::Int),
            Field("NAME", Kind::Reference),
            Field("LABELS", Kind::Reference),
            Field("PATTERN_TEXT", Kind::String),
            Field("COLOUR_TEXT", Kind::String),
            Method("parse", parse),
            Method("names", names),
            Method("labelKey", label_key),
        ],
        instance: &[
            Field("_values", Kind::Reference),
            Field("_patterns", Kind::Reference),
            Field("_sizes", Kind::Int),
            Field("_colours", Kind::Reference),
            Method("value", value),
            Method("count", count),
            Method("stepped", stepped),
            Method("choosing", choosing),
            Method("canStep", can_step),
            Method("equals", equals),
            Read("patternName", get_pattern_name),
            Read("colourName", get_colour_name),
            Method("text", text),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn parse(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let raw = Value::arg(args, 0);

        let mut stepper: Value;

        if ((raw.missing()) || (!(u.is(u.get(raw, "patterns")?, u.class("Array")?))))
            || (!(u.is(u.get(raw, "colours")?, u.class("Array")?)))
        {
            return Ok(Null);
        }
        let patterns = u.send(
            this,
            "names",
            &[
                u.cast(u.get(raw, "patterns")?, u.class("Array")?),
                u.get(this, "MAX_PATTERNS")?,
            ],
        )?;
        let colours = u.send(
            this,
            "names",
            &[
                u.cast(u.get(raw, "colours")?, u.class("Array")?),
                u.get(this, "MAX_COLOURS")?,
            ],
        )?;
        let sizes = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(raw, "sizes")?)))),
        ));
        if ((((patterns.missing()) || (colours.missing()))
            || (u.compare(sizes, Number(1.0), Comparison::Less)))
            || (u.compare(sizes, u.get(this, "MAX_SIZES")?, Comparison::Greater)))
            || (!u.equals(Number(u.number(u.get(raw, "sizes")?)), sizes))
        {
            return Ok(Null);
        }
        let values = u.list(&[
            u.get(raw, "pattern")?,
            u.get(raw, "size")?,
            u.get(raw, "colour")?,
            u.get(raw, "brightness")?,
        ]);
        let choice0 = u.construct(
            u.class("survarium.upgrade.ReticleChoice")?,
            &[
                u.list(&[
                    Number(f64::from(u.int(u.get(raw, "pattern")?))),
                    Number(f64::from(u.int(u.get(raw, "size")?))),
                    Number(f64::from(u.int(u.get(raw, "colour")?))),
                    Number(f64::from(u.int(u.get(raw, "brightness")?))),
                ]),
                patterns,
                sizes,
                colours,
            ],
        )?;
        {
            let iteration_values = u.get(this, "STEPPERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                stepper = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                if ((!u.equals(
                    Number(u.number(u.at(values, stepper)?)),
                    u.send(choice0, "value", &[stepper])?,
                )) || (u.compare(
                    u.send(choice0, "value", &[stepper])?,
                    Number(0.0),
                    Comparison::Less,
                ))) || (u.compare(
                    u.send(choice0, "value", &[stepper])?,
                    u.send(choice0, "count", &[stepper])?,
                    Comparison::GreaterEqual,
                )) {
                    return Ok(Null);
                }
            }
        }
        Ok(choice0)
    }

    fn names(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let raw = Value::arg(args, 0);
        let max = Number(f64::from(u.int(Value::arg(args, 1))));

        let mut name: Value;
        let out = u.list(&[]);

        if (u.compare(u.get(raw, "length")?, Number(1.0), Comparison::Less))
            || (u.compare(u.get(raw, "length")?, max, Comparison::Greater))
        {
            return Ok(Null);
        }
        {
            let iteration_values = raw;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.at(iteration_values, key_of)?;
                if (!(u.is(name, u.class("String")?)))
                    || (!(u.truth(u.send(u.get(this, "NAME")?, "test", &[u.string(name)])?)))
                {
                    return Ok(Null);
                }
                u.send(out, "push", &[u.string(name)])?;
            }
        }
        Ok(out)
    }

    fn value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stepper = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(Number(f64::from(
            u.int(u.at(u.get(this, "_values")?, stepper)?),
        ))))))
    }

    fn count(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stepper = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(
            if u.equals(
                stepper,
                u.get(u.class("survarium.upgrade.ReticleChoice")?, "PATTERN")?,
            ) {
                Number(f64::from(u.int(u.path(this, &["_patterns", "length"])?)))
            } else {
                if u.equals(
                    stepper,
                    u.get(u.class("survarium.upgrade.ReticleChoice")?, "SIZE")?,
                ) {
                    u.get(this, "_sizes")?
                } else {
                    if u.equals(
                        stepper,
                        u.get(u.class("survarium.upgrade.ReticleChoice")?, "COLOUR")?,
                    ) {
                        Number(f64::from(u.int(u.path(this, &["_colours", "length"])?)))
                    } else {
                        u.plus(
                            u.get(
                                u.class("survarium.upgrade.ReticleChoice")?,
                                "BRIGHTNESS_MAX",
                            )?,
                            Number(1.0),
                        )
                    }
                }
            },
        ))))
    }

    fn stepped(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stepper = Number(f64::from(u.int(Value::arg(args, 0))));
        let direction = Number(f64::from(u.int(Value::arg(args, 1))));

        let n = Number(f64::from(u.int(u.send(this, "count", &[stepper])?)));
        let mut next = Number(f64::from(u.int(u.plus(
            u.send(this, "value", &[stepper])?,
            if u.compare(direction, Number(0.0), Comparison::Less) {
                Number(-1.0)
            } else {
                Number(1.0)
            },
        ))));
        if u.equals(
            stepper,
            u.get(u.class("survarium.upgrade.ReticleChoice")?, "BRIGHTNESS")?,
        ) {
            next = Number(f64::from(u.int(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            u.get(
                                u.class("survarium.upgrade.ReticleChoice")?,
                                "BRIGHTNESS_MAX",
                            )?,
                            next,
                        ],
                    )?,
                ],
            )?)));
        } else {
            next = Number(f64::from(u.int(Number(
                (u.number(u.plus(Number((u.number(next)) % (u.number(n))), n))) % (u.number(n)),
            ))));
        }
        u.send(this, "choosing", &[stepper, next])
    }

    fn choosing(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stepper = Number(f64::from(u.int(Value::arg(args, 0))));
        let next = Number(f64::from(u.int(Value::arg(args, 1))));

        if ((u.compare(next, Number(0.0), Comparison::Less))
            || (u.compare(
                next,
                u.send(this, "count", &[stepper])?,
                Comparison::GreaterEqual,
            )))
            || (u.equals(next, u.send(this, "value", &[stepper])?))
        {
            return Ok(this);
        }
        let values = u.send(u.get(this, "_values")?, "concat", &[])?;
        u.put(values, stepper, next)?;
        u.construct(
            u.class("survarium.upgrade.ReticleChoice")?,
            &[
                values,
                u.get(this, "_patterns")?,
                u.get(this, "_sizes")?,
                u.get(this, "_colours")?,
            ],
        )
    }

    fn can_step(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stepper = Number(f64::from(u.int(Value::arg(args, 0))));
        let direction = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(Flag(!u.equals(
            u.send(this, "stepped", &[stepper, direction])?,
            this,
        )))
    }

    fn equals(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let other = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = {
                        let test = Flag(!other.missing());
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(
                                u.send(u.get(this, "_values")?, "join", &[u.text(",")])?,
                                u.send(u.get(other, "_values")?, "join", &[u.text(",")])?,
                            ))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.get(this, "_sizes")?, u.get(other, "_sizes")?))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(
                        u.send(u.get(this, "_patterns")?, "join", &[u.text(",")])?,
                        u.send(u.get(other, "_patterns")?, "join", &[u.text(",")])?,
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.send(u.get(this, "_colours")?, "join", &[u.text(",")])?,
                    u.send(u.get(other, "_colours")?, "join", &[u.text(",")])?,
                ))
            }
        })))
    }

    fn label_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stepper = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(u.at(u.get(this, "LABELS")?, stepper)?, Kind::String))
    }

    fn get_pattern_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.at(
                u.get(this, "_patterns")?,
                u.send(
                    this,
                    "value",
                    &[u.get(u.class("survarium.upgrade.ReticleChoice")?, "PATTERN")?],
                )?,
            )?,
            Kind::String,
        ))
    }

    fn get_colour_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.at(
                u.get(this, "_colours")?,
                u.send(
                    this,
                    "value",
                    &[u.get(u.class("survarium.upgrade.ReticleChoice")?, "COLOUR")?],
                )?,
            )?,
            Kind::String,
        ))
    }

    fn text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stepper = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.equals(
            stepper,
            u.get(u.class("survarium.upgrade.ReticleChoice")?, "PATTERN")?,
        ) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.plus(
                        u.get(u.class("survarium.upgrade.ReticleChoice")?, "PATTERN_TEXT")?,
                        u.get(this, "patternName")?,
                    )],
                )?,
                Kind::String,
            ));
        }
        if u.equals(
            stepper,
            u.get(u.class("survarium.upgrade.ReticleChoice")?, "COLOUR")?,
        ) {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.plus(
                        u.get(u.class("survarium.upgrade.ReticleChoice")?, "COLOUR_TEXT")?,
                        u.get(this, "colourName")?,
                    )],
                )?,
                Kind::String,
            ));
        }
        if u.equals(
            stepper,
            u.get(u.class("survarium.upgrade.ReticleChoice")?, "SIZE")?,
        ) {
            return Ok(u.coerce(
                u.add(&[
                    u.send(
                        this,
                        "value",
                        &[u.get(u.class("survarium.upgrade.ReticleChoice")?, "SIZE")?],
                    )?,
                    Number(1.0),
                    u.text("/"),
                    u.get(this, "_sizes")?,
                ]),
                Kind::String,
            ));
        }
        Ok(u.coerce(
            u.string(u.send(
                this,
                "value",
                &[u.get(u.class("survarium.upgrade.ReticleChoice")?, "BRIGHTNESS")?],
            )?),
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SIZE", Number(1.0))?;
        u.set(this, "COLOUR", Number(2.0))?;
        u.set(this, "BRIGHTNESS", Number(3.0))?;
        u.set(
            this,
            "STEPPERS",
            u.list(&[
                u.get(this, "PATTERN")?,
                u.get(this, "SIZE")?,
                u.get(this, "COLOUR")?,
                u.get(this, "BRIGHTNESS")?,
            ]),
        )?;
        u.set(this, "BRIGHTNESS_MAX", Number(10.0))?;
        u.set(this, "MAX_PATTERNS", Number(16.0))?;
        u.set(this, "MAX_SIZES", Number(8.0))?;
        u.set(this, "MAX_COLOURS", Number(8.0))?;
        u.set(this, "NAME", u.pattern("^[a-z0-9_]{1,23}$", "")?)?;
        u.set(
            this,
            "LABELS",
            u.list(&[
                u.text("st_srp_reticle_pattern"),
                u.text("st_srp_reticle_size"),
                u.text("st_srp_reticle_colour"),
                u.text("st_srp_reticle_brightness"),
            ]),
        )?;
        u.set(this, "PATTERN_TEXT", u.text("st_srp_reticle_pattern_"))?;
        u.set(this, "COLOUR_TEXT", u.text("st_srp_reticle_colour_"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let values = Value::arg(args, 0);
        let patterns = Value::arg(args, 1);
        let sizes = Number(f64::from(u.int(Value::arg(args, 2))));
        let colours = Value::arg(args, 3);
        u.base_init(this, "Object", &[])?;
        u.set(this, "_values", values)?;
        u.set(this, "_patterns", patterns)?;
        u.set(this, "_sizes", sizes)?;
        u.set(this, "_colours", colours)?;
        Ok(Undefined)
    }
}

pub mod reticle_panel {
    use super::*;
    pub const RETICLE_PANEL: Panel = Panel {
        name: "survarium.upgrade.ReticlePanel",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("WIDTH", Kind::Int),
            Field("INSET", Kind::Int),
            Field("INNER", Kind::Int),
            Field("ROW", Kind::Int),
            Field("KEYS", Kind::Reference),
            Method("send", send),
        ],
        instance: &[
            Field("dialog", Kind::Reference),
            Field("shortcuts", Kind::Reference),
            Field("buyButton", Kind::Reference),
            Field("itemName", Kind::Reference),
            Field("closeButton", Kind::Reference),
            Field("hint", Kind::Reference),
            Field("labels", Kind::Reference),
            Field("values", Kind::Reference),
            Field("options", Kind::Reference),
            Field("slots", Kind::Reference),
            Field("slider", Kind::Reference),
            Field("rows", Kind::Reference),
            Field("shield", Kind::Reference),
            Field("obscured", Kind::Reference),
            Field("_current", Kind::Reference),
            Field("inventory", Kind::Reference),
            Field("window", Kind::Reference),
            Field("previous", Kind::Reference),
            Field("selected", Kind::Reference),
            Field("scroll", Kind::Number),
            Field("choice", Kind::Reference),
            Field("dragStart", Kind::Reference),
            Field("fitted", Kind::Reference),
            Read("current", get_current),
            Method("open", open),
            Method("shown", shown),
            Method("choose", choose),
            Method("pick", pick),
            Method("onSlot", on_slot),
            Method("layout", layout),
            Method("plate", plate),
            Method("obscure", obscure),
            Method("onReset", on_reset),
            Method("close", close),
            Method("refresh", refresh),
            Method("show", show),
            Method("drawOptions", draw_options),
            Method("onOption", on_option),
            Method("drawBrightness", draw_brightness),
            Method("onBrightness", on_brightness),
            Method("moveBrightness", move_brightness),
            Method("endBrightness", end_brightness),
            Method("apply", apply),
            Method("save", save),
            Method("preview", preview),
            Method("onBuy", on_buy),
            Method("buy", buy),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_current(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_current")
    }

    fn open(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list = Value::arg(args, 0);
        let item = Value::arg(args, 1);

        let mut key: Value;
        u.set(this, "inventory", list)?;
        u.set(
            this,
            "window",
            u.cast(
                u.at(
                    u.path(this, &["inventory", "parent"])?,
                    u.text("modifierWindow"),
                )?,
                u.class("survarium.upgrade.UpgradeWindow")?,
            ),
        )?;
        let grid = u.path(this, &["inventory", "itemsTileList"])?;
        u.set(
            this,
            "previous",
            u.cast(
                u.get(grid, "dataProvider")?,
                u.class("scaleform.clik.data.DataProvider")?,
            ),
        )?;
        u.set(
            this,
            "selected",
            if (u.truth(u.get(this, "previous")?))
                && (u.compare(
                    u.get(grid, "selectedIndex")?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                ))
            {
                u.cast(
                    u.at(u.get(this, "previous")?, u.get(grid, "selectedIndex")?)?,
                    u.class("survarium.data.ItemData")?,
                )
            } else {
                Null
            },
        )?;
        u.set(this, "scroll", u.get(grid, "scrollPosition")?)?;
        {
            let iteration_values = u.list(&[
                u.text("player_profile"),
                u.text("item_control"),
                u.text("dragRegion"),
            ]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                if u.has(key, u.path(this, &["inventory", "parent"])?) {
                    u.send(
                        this,
                        "obscure",
                        &[u.cast(
                            u.at(u.path(this, &["inventory", "parent"])?, key)?,
                            u.class("DisplayObject")?,
                        )],
                    )?;
                }
            }
        }
        if u.truth(u.get(this, "window")?) {
            u.set(
                u.get(this, "window")?,
                "alpha",
                u.set(
                    u.path(this, &["window", "infoContainer"])?,
                    "alpha",
                    Number(0.0),
                )?,
            )?;
        }
        u.send(u.path(this, &["inventory", "parent"])?, "addChild", &[this])?;
        u.send(
            grid,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "pick")?,
                Flag(true),
                Number(100.0),
            ],
        )?;
        u.send(
            grid,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "pick")?,
                Flag(true),
                Number(100.0),
            ],
        )?;
        u.send(
            grid,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "pick")?,
                Flag(true),
                Number(100.0),
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "layout")?,
                Flag(false),
                Number(-1.0),
            ],
        )?;
        u.set(this, "doubleClickEnabled", Flag(true))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "onReset")?,
            ],
        )?;
        u.send(this, "choose", &[item])?;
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

    fn shown(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(!u.get(this, "stage")?.missing());
            if !u.truth(test) {
                test
            } else {
                u.get(this, "visible")?
            }
        })))
    }

    fn choose(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        if (item == u.get(this, "_current")?) || (!(u.truth(item))) {
            return Ok(Undefined);
        }
        let offer = u.send(u.get(this, "inventory")?, "reticleOffer", &[item])?;
        if (!(u.truth(u.get(item, "reticle")?))) && (!(u.truth(offer))) {
            return Ok(Undefined);
        }
        u.send(this, "endBrightness", &[])?;
        u.set(this, "_current", item)?;
        if u.truth(offer) {
            u.send(this, "preview", &[offer])?;
        } else {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("srp_inspect_reticle"), u.get(item, "itemId")?],
            )?;
        }
        u.send(this, "refresh", &[])?;
        Ok(Undefined)
    }

    fn pick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mouse: Value;
        let mut target = u.cast(u.get(e, "target")?, u.class("DisplayObject")?);

        while (u.truth(target))
            && (!u.equals(target, u.path(this, &["inventory", "itemsTileList"])?))
        {
            u.iteration()?;
            if u.is(
                target,
                u.class("scaleform.clik.interfaces.IListItemRenderer")?,
            ) {
                u.send(e, "stopImmediatePropagation", &[])?;
                mouse = u.cast(e, u.class("scaleform.gfx.MouseEventEx")?);
                if !u.equals(u.get(e, "type")?, u.get(u.class("MouseEvent")?, "CLICK")?) {
                    return Ok(Undefined);
                }
                if (u.truth(mouse)) && (u.equals(u.get(mouse, "buttonIdx")?, Number(1.0))) {
                    u.send(
                        u.get(this, "inventory")?,
                        "showContextMenu",
                        &[u.cast(target, u.class("scaleform.clik.controls.DragSlot")?)],
                    )?;
                } else if (!(u.truth(mouse))) || (u.equals(u.get(mouse, "buttonIdx")?, Number(0.0)))
                {
                    u.send(
                        u.get(this, "inventory")?,
                        "editReticle",
                        &[u.cast(u.get(target, "data")?, u.class("survarium.data.ItemData")?)],
                    )?;
                }
                return Ok(Undefined);
            }
            target = u.get(target, "parent")?;
        }
        Ok(Undefined)
    }

    fn on_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.send(
            u.get(this, "inventory")?,
            "editReticle",
            &[u.cast(
                u.at(
                    u.get(this, "fitted")?,
                    u.send(
                        u.get(this, "slots")?,
                        "indexOf",
                        &[u.get(e, "currentTarget")?],
                    )?,
                )?,
                u.class("survarium.data.ItemData")?,
            )],
        )?;
        Ok(Undefined)
    }

    fn layout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let w = Number(u.number(u.get(u.class("MainScene")?, "stageWidth")?));
        let h = Number(u.number(u.get(u.class("MainScene")?, "stageHeight")?));
        let top = Number(u.number(u.send(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "columnTop",
            &[u.get(this, "inventory")?],
        )?));
        let right = Number(u.number(u.send(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "columnRight",
            &[u.get(this, "inventory")?],
        )?));
        u.set(
            u.get(this, "buyButton")?,
            "y",
            Number(
                (u.number(u.add(&[
                    u.path(this, &["rows", "y"])?,
                    u.path(this, &["slider", "y"])?,
                    u.get(u.class("survarium.upgrade.ReticlePanel")?, "ROW")?,
                ]))) - (31.0),
            ),
        )?;
        let height = Number(f64::from(u.int(u.plus(
            u.path(this, &["buyButton", "y"])?,
            if u.truth(u.path(this, &["buyButton", "visible"])?) {
                Number(58.0)
            } else {
                Number(10.0)
            },
        ))));
        u.send(u.path(this, &["dialog", "graphics"])?, "clear", &[])?;
        u.send(
            this,
            "plate",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.upgrade.ReticlePanel")?, "WIDTH")?,
                height,
                Number(198410.0),
            ],
        )?;
        u.send(
            this,
            "plate",
            &[
                Number(2.0),
                Number(2.0),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "WIDTH")?)) - (4.0),
                ),
                Number((u.number(height)) - (4.0)),
                Number(3622992.0),
            ],
        )?;
        u.send(
            this,
            "plate",
            &[
                Number(3.0),
                Number(3.0),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "WIDTH")?)) - (6.0),
                ),
                Number((u.number(height)) - (6.0)),
                Number(989214.0),
            ],
        )?;
        u.send(
            this,
            "plate",
            &[
                Number(3.0),
                Number(3.0),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "WIDTH")?)) - (6.0),
                ),
                Number(50.0),
                Number(593684.0),
            ],
        )?;
        u.send(
            this,
            "plate",
            &[
                Number(3.0),
                Number(53.0),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "WIDTH")?)) - (6.0),
                ),
                Number(1.0),
                Number(11701590.0),
            ],
        )?;
        u.set(
            u.get(this, "dialog")?,
            "scaleX",
            u.set(
                u.get(this, "dialog")?,
                "scaleY",
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(1.0),
                        Number((((u.number(h)) - (u.number(top))) - (60.0)) / (u.number(height))),
                    ],
                )?,
            )?,
        )?;
        u.set(
            u.get(this, "dialog")?,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (u.number(right))
                        - ((u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "WIDTH")?))
                            * (u.number(u.path(this, &["dialog", "scaleX"])?))),
                )],
            )?,
        )?;
        u.set(u.get(this, "dialog")?, "y", top)?;
        u.send(
            u.get(this, "hint")?,
            "place",
            &[Number(0.0), u.path(this, &["dialog", "x"])?, h],
        )?;
        u.send(u.get(this, "graphics")?, "clear", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[Number(264461.0), Number(0.01)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), u.path(this, &["dialog", "x"])?, h],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.send(u.path(this, &["shield", "graphics"])?, "clear", &[])?;
        let grid = u.path(this, &["inventory", "itemsTileList"])?;
        let p = u.send(
            this,
            "globalToLocal",
            &[u.send(
                grid,
                "localToGlobal",
                &[u.construct(u.class("Point")?, &[])?],
            )?],
        )?;
        u.send(
            u.path(this, &["shield", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.01)],
        )?;
        u.send(
            u.path(this, &["shield", "graphics"])?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, Number(100.0)],
        )?;
        u.send(
            u.path(this, &["shield", "graphics"])?,
            "drawRect",
            &[Number(0.0), Number((u.number(h)) - (60.0)), w, Number(60.0)],
        )?;
        u.send(
            u.path(this, &["shield", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(100.0),
                Number(92.0),
                Number((u.number(h)) - (160.0)),
            ],
        )?;
        u.send(
            u.path(this, &["shield", "graphics"])?,
            "drawRect",
            &[
                u.plus(u.path(this, &["inventory", "x"])?, Number(580.0)),
                Number(100.0),
                Number(((u.number(w)) - (u.number(u.path(this, &["inventory", "x"])?))) - (580.0)),
                Number((u.number(h)) - (160.0)),
            ],
        )?;
        u.send(u.path(this, &["shield", "graphics"])?, "endFill", &[])?;
        u.send(
            u.path(this, &["shield", "graphics"])?,
            "beginFill",
            &[Number(264461.0), Number(0.42)],
        )?;
        u.send(
            u.path(this, &["shield", "graphics"])?,
            "drawRect",
            &[
                u.path(this, &["inventory", "x"])?,
                u.path(this, &["inventory", "y"])?,
                Number(580.0),
                Number((u.number(u.get(p, "y")?)) - (u.number(u.path(this, &["inventory", "y"])?))),
            ],
        )?;
        u.send(
            u.path(this, &["shield", "graphics"])?,
            "drawRect",
            &[
                u.path(this, &["inventory", "x"])?,
                u.plus(u.get(p, "y")?, u.get(grid, "height")?),
                Number(580.0),
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(0.0),
                        Number(
                            (((u.number(h)) - (60.0)) - (u.number(u.get(p, "y")?)))
                                - (u.number(u.get(grid, "height")?)),
                        ),
                    ],
                )?,
            ],
        )?;
        u.send(u.path(this, &["shield", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn plate(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(f64::from(u.int(Value::arg(args, 0))));
        let y = Number(f64::from(u.int(Value::arg(args, 1))));
        let w = Number(f64::from(u.int(Value::arg(args, 2))));
        let h = Number(f64::from(u.int(Value::arg(args, 3))));
        let colour = Number(f64::from(u.int(Value::arg(args, 4)) as u32));
        u.send(
            u.path(this, &["dialog", "graphics"])?,
            "beginFill",
            &[colour],
        )?;
        u.send(
            u.path(this, &["dialog", "graphics"])?,
            "drawRect",
            &[x, y, w, h],
        )?;
        u.send(u.path(this, &["dialog", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn obscure(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let layer = Value::arg(args, 0);
        if u.truth(layer) {
            u.send(
                u.get(this, "obscured")?,
                "push",
                &[u.record(&[("layer", layer), ("visible", u.get(layer, "visible")?)])],
            )?;
            u.set(layer, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn on_reset(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.equals(u.get(e, "target")?, this) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("srp_inspect_reset")],
            )?;
        }
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut entry: Value;
        if !(u.truth(u.get(this, "_current")?)) {
            return Ok(Undefined);
        }
        u.send(this, "endBrightness", &[])?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("srp_end_inspection")],
        )?;
        let grid = u.path(this, &["inventory", "itemsTileList"])?;
        u.send(
            grid,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "pick")?,
                Flag(true),
            ],
        )?;
        u.send(
            grid,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "pick")?,
                Flag(true),
            ],
        )?;
        u.send(
            grid,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                u.get(this, "pick")?,
                Flag(true),
            ],
        )?;
        u.set(this, "_current", Null)?;
        u.send(u.get(this, "inventory")?, "resumeInventory", &[])?;
        u.set(
            grid,
            "selectedIndex",
            if (u.truth(u.get(this, "selected")?)) && (u.truth(u.get(grid, "dataProvider")?)) {
                u.send(
                    u.cast(u.get(grid, "dataProvider")?, u.class("Array")?),
                    "indexOf",
                    &[u.get(this, "selected")?],
                )?
            } else {
                Number(-1.0)
            },
        )?;
        u.send(grid, "validateNow", &[])?;
        u.set(grid, "scrollPosition", u.get(this, "scroll")?)?;
        u.set(this, "previous", Null)?;
        u.set(this, "selected", Null)?;
        {
            let iteration_values = u.get(this, "obscured")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                entry = u.at(iteration_values, key_of)?;
                u.set(u.get(entry, "layer")?, "visible", u.get(entry, "visible")?)?;
            }
        }
        u.set(u.get(this, "obscured")?, "length", Number(0.0))?;
        if u.truth(u.get(this, "window")?) {
            u.set(u.get(this, "window")?, "alpha", Number(1.0))?;
            u.set(
                u.path(this, &["window", "infoContainer"])?,
                "alpha",
                Number(1.0),
            )?;
        }
        u.send(u.class("survarium.controls.Modals")?, "leave", &[this])?;
        if u.truth(u.get(this, "stage")?) {
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[u.get(u.class("Event")?, "RESIZE")?, u.get(this, "layout")?],
            )?;
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                    u.get(this, "onReset")?,
                ],
            )?;
            if (u.truth(u.path(this, &["stage", "focus"])?))
                && (u.truth(u.send(this, "contains", &[u.path(this, &["stage", "focus"])?])?))
            {
                u.set(u.get(this, "stage")?, "focus", Null)?;
            }
        }
        if u.truth(u.get(this, "parent")?) {
            u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        }
        u.set(this, "inventory", Null)?;
        u.set(this, "fitted", Null)?;
        u.set(this, "window", Null)?;
        Ok(Undefined)
    }

    fn refresh(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut item: Value;

        let grid = u.path(this, &["inventory", "itemsTileList"])?;
        let items = u.send(u.get(this, "inventory")?, "reticleItems", &[])?;
        let mut same = Flag(u.truth({
            let test = Flag(!u.equals(u.get(grid, "dataProvider")?, u.get(this, "previous")?));
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    u.get(items, "length")?,
                    u.path(grid, &["dataProvider", "length"])?,
                ))
            }
        }));
        let mut i = Number(0.0);
        while (u.truth(same)) && (u.compare(i, u.get(items, "length")?, Comparison::Less)) {
            u.iteration()?;
            same = Flag(u.at(items, i)? == u.at(u.get(grid, "dataProvider")?, i)?);
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if !(u.truth(same)) {
            u.set(grid, "dataProvider", items)?;
        } else {
            u.send(u.get(grid, "dataProvider")?, "invalidate", &[])?;
        }
        u.set(
            grid,
            "selectedIndex",
            u.send(
                u.cast(items, u.class("Array")?),
                "indexOf",
                &[u.get(this, "_current")?],
            )?,
        )?;
        u.send(grid, "validateNow", &[])?;
        u.set(
            this,
            "fitted",
            if u.truth(u.get(this, "window")?) {
                u.path(this, &["window", "reticleSlots"])?
            } else {
                u.list(&[])
            },
        )?;
        let has_slots = Flag(u.truth({
            let test = {
                let test = {
                    let test = {
                        let test =
                            Flag(u.equals(u.path(this, &["fitted", "length"])?, Number(2.0)));
                        if !u.truth(test) {
                            test
                        } else {
                            u.at(u.get(this, "fitted")?, Number(0.0))?
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        u.get(u.at(u.get(this, "fitted")?, Number(0.0))?, "reticle")?
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    u.at(u.get(this, "fitted")?, Number(1.0))?
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.get(u.at(u.get(this, "fitted")?, Number(1.0))?, "reticle")?
            }
        }));
        i = Number(0.0);
        while u.compare(i, u.path(this, &["slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            slot = u.at(u.get(this, "slots")?, i)?;
            item = u.cast(
                u.at(u.get(this, "fitted")?, i)?,
                u.class("survarium.data.ItemData")?,
            );
            u.set(slot, "visible", has_slots)?;
            if !(u.truth(u.get(slot, "visible")?)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            u.set(
                slot,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[if u.equals(i, Number(0.0)) {
                        u.text("st_srp_scope_slot")
                    } else {
                        u.text("st_srp_second_sight")
                    }],
                )?,
            )?;
            u.set(slot, "chosen", Flag(item == u.get(this, "_current")?))?;
            u.send(
                u.class("survarium.upgrade.ReticlePreview")?,
                "badge",
                &[
                    slot,
                    u.get(item, "reticle")?,
                    Number(26.0),
                    Number(28.0),
                    Number(40.0),
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            u.get(this, "rows")?,
            "y",
            if u.truth(has_slots) {
                Number(134.0)
            } else {
                Number(70.0)
            },
        )?;
        u.set(
            u.get(this, "buyButton")?,
            "visible",
            Flag(u.equals(u.path(this, &["_current", "descriptor"])?, Number(200.0))),
        )?;
        if u.truth(u.path(this, &["buyButton", "visible"])?) {
            u.set(
                u.get(this, "buyButton")?,
                "text",
                u.add(&[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("buy")],
                    )?,
                    u.text("   "),
                    u.path(this, &["_current", "cost"])?,
                ]),
            )?;
        }
        u.send(
            u.class("survarium.upgrade.SightButton")?,
            "fit",
            &[
                u.get(this, "itemName")?,
                u.path(this, &["_current", "name"])?,
                Number(16111264.0),
                Number(24.0),
                u.text("left"),
            ],
        )?;
        let live = if u.truth(u.path(this, &["buyButton", "visible"])?) {
            u.get(this, "choice")?
        } else {
            u.path(this, &["_current", "reticle"])?
        };
        u.send(
            this,
            "show",
            &[if u.truth(u.get(this, "dragStart")?) {
                u.send(
                    live,
                    "choosing",
                    &[
                        Number(3.0),
                        u.send(u.get(this, "choice")?, "value", &[Number(3.0)])?,
                    ],
                )?
            } else {
                live
            }],
        )?;
        u.send(this, "layout", &[])?;
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut field: Value;
        u.set(this, "choice", value)?;
        let extra = Number(f64::from(u.int(
            if u.compare(
                u.send(u.get(this, "choice")?, "count", &[Number(0.0)])?,
                Number(8.0),
                Comparison::Greater,
            ) {
                Number(50.0)
            } else {
                Number(0.0)
            },
        )));
        u.set(
            u.get(this, "slider")?,
            "y",
            u.add(&[
                Number(
                    (3.0) * (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "ROW")?)),
                ),
                extra,
                Number(33.0),
            ]),
        )?;
        {
            let iteration_values =
                u.get(u.class("survarium.upgrade.ReticleChoice")?, "STEPPERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                field = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                u.set(
                    u.at(u.get(this, "labels")?, field)?,
                    "y",
                    u.set(
                        u.at(u.get(this, "values")?, field)?,
                        "y",
                        u.plus(
                            Number(
                                (u.number(field))
                                    * (u.number(
                                        u.get(u.class("survarium.upgrade.ReticlePanel")?, "ROW")?,
                                    )),
                            ),
                            if u.equals(field, Number(0.0)) {
                                Number(0.0)
                            } else {
                                extra
                            },
                        ),
                    )?,
                )?;
                u.set(
                    u.at(u.get(this, "shortcuts")?, field)?,
                    "y",
                    u.add(&[
                        Number(
                            (u.number(field))
                                * (u.number(
                                    u.get(u.class("survarium.upgrade.ReticlePanel")?, "ROW")?,
                                )),
                        ),
                        extra,
                        Number(79.0),
                    ]),
                )?;
                u.send(
                    u.class("survarium.upgrade.SightButton")?,
                    "fit",
                    &[
                        u.at(u.get(this, "labels")?, field)?,
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.send(
                                u.class("survarium.upgrade.ReticleChoice")?,
                                "labelKey",
                                &[field],
                            )?],
                        )?,
                        Number(11845831.0),
                        Number(21.0),
                        u.text("left"),
                    ],
                )?;
                u.send(
                    u.class("survarium.upgrade.SightButton")?,
                    "fit",
                    &[
                        u.at(u.get(this, "values")?, field)?,
                        u.send(u.get(this, "choice")?, "text", &[field])?,
                        Number(15725554.0),
                        Number(22.0),
                        u.text("right"),
                    ],
                )?;
                if u.equals(field, Number(3.0)) {
                    u.send(this, "drawBrightness", &[])?;
                } else {
                    u.send(this, "drawOptions", &[field])?;
                }
            }
        }
        Ok(Undefined)
    }

    fn draw_options(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut i: Value;
        let mut b: Value;
        let mut icon: Value;
        let mut option: Value;
        let buttons = u.at(u.get(this, "options")?, field)?;
        let n = Number(f64::from(u.int(u.send(
            u.get(this, "choice")?,
            "count",
            &[field],
        )?)));
        let columns = Number(f64::from(u.int(
            if u.compare(n, Number(8.0), Comparison::Greater) {
                u.send(u.class("Math")?, "ceil", &[Number((u.number(n)) / (2.0))])?
            } else {
                n
            },
        )));
        let width = Number(f64::from(u.int(Number(
            (u.number(u.send(
                u.class("Math")?,
                "floor",
                &[Number(
                    (u.number(u.plus(
                        u.get(u.class("survarium.upgrade.ReticlePanel")?, "INNER")?,
                        Number(4.0),
                    ))) / (u.number(columns)),
                )],
            )?)) - (4.0),
        ))));
        let height = Number(f64::from(u.int(Number(46.0))));
        if !u.equals(u.get(buttons, "length")?, n) {
            while u.truth(u.get(buttons, "length")?) {
                u.iteration()?;
                u.send(
                    u.get(this, "rows")?,
                    "removeChild",
                    &[u.send(buttons, "pop", &[])?],
                )?;
            }
            i = Number(0.0);
            while u.compare(i, n, Comparison::Less) {
                u.iteration()?;
                b = u.construct(u.class("survarium.upgrade.SightButton")?, &[width, height])?;
                u.set(
                    b,
                    "x",
                    u.plus(
                        u.get(u.class("survarium.upgrade.ReticlePanel")?, "INSET")?,
                        Number(
                            ((u.number(i)) % (u.number(columns)))
                                * (u.number(u.plus(width, Number(4.0)))),
                        ),
                    ),
                )?;
                u.send(
                    b,
                    "addEventListener",
                    &[u.text("buttonClick"), u.get(this, "onOption")?],
                )?;
                u.send(u.get(this, "rows")?, "addChild", &[b])?;
                u.send(buttons, "push", &[b])?;
                icon = if u.equals(field, Number(0.0)) {
                    u.construct(u.class("survarium.upgrade.ReticlePreview")?, &[Flag(false)])?
                } else {
                    u.construct(u.class("Sprite")?, &[])?
                };
                u.set(
                    icon,
                    "mouseEnabled",
                    u.set(icon, "mouseChildren", Flag(false))?,
                )?;
                u.set(icon, "name", u.text("symbol"))?;
                u.set(
                    icon,
                    "x",
                    Number(f64::from(u.int(Number((u.number(width)) / (2.0))))),
                )?;
                u.set(
                    icon,
                    "y",
                    Number((f64::from(u.int(Number((u.number(height)) / (2.0))))) - (1.0)),
                )?;
                u.send(b, "addChild", &[icon])?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        i = Number(0.0);
        while u.compare(i, n, Comparison::Less) {
            u.iteration()?;
            b = u.at(buttons, i)?;
            u.set(
                b,
                "y",
                u.add(&[
                    u.get(u.at(u.get(this, "labels")?, field)?, "y")?,
                    Number(31.0),
                    Number(
                        (f64::from(u.int(Number((u.number(i)) / (u.number(columns))))))
                            * (u.number(u.plus(height, Number(4.0)))),
                    ),
                ]),
            )?;
            u.set(
                b,
                "chosen",
                Flag(u.equals(u.send(u.get(this, "choice")?, "value", &[field])?, i)),
            )?;
            icon = u.cast(
                u.send(b, "getChildByName", &[u.text("symbol")])?,
                u.class("Sprite")?,
            );
            option = u.send(u.get(this, "choice")?, "choosing", &[field, i])?;
            u.send(u.get(icon, "graphics")?, "clear", &[])?;
            if u.equals(field, Number(0.0)) {
                u.set(
                    icon,
                    "scaleX",
                    u.set(
                        icon,
                        "scaleY",
                        Number(
                            (u.number(u.send(
                                u.class("Math")?,
                                "min",
                                &[
                                    Number((u.number(width)) - (6.0)),
                                    Number((u.number(height)) - (8.0)),
                                ],
                            )?)) / (98.0),
                        ),
                    )?,
                )?;
                u.send(
                    u.cast(icon, u.class("survarium.upgrade.ReticlePreview")?),
                    "show",
                    &[
                        u.send(option, "choosing", &[Number(1.0), Number(0.0)])?,
                        Flag(true),
                    ],
                )?;
            } else if u.equals(field, Number(1.0)) {
                u.send(
                    u.get(icon, "graphics")?,
                    "beginFill",
                    &[if u.truth(u.get(b, "chosen")?) {
                        Number(16111264.0)
                    } else {
                        Number(12438997.0)
                    }],
                )?;
                u.send(
                    u.get(icon, "graphics")?,
                    "drawCircle",
                    &[
                        Number(0.0),
                        Number(0.0),
                        Number(
                            (10.0)
                                - (((6.0) * (u.number(i)))
                                    / (u.number(u.send(
                                        u.class("Math")?,
                                        "max",
                                        &[Number(1.0), Number((u.number(n)) - (1.0))],
                                    )?))),
                        ),
                    ],
                )?;
                u.send(u.get(icon, "graphics")?, "endFill", &[])?;
            } else {
                u.send(
                    u.get(icon, "graphics")?,
                    "beginFill",
                    &[u.send(
                        u.class("survarium.upgrade.ReticlePreview")?,
                        "swatch",
                        &[option],
                    )?],
                )?;
                u.send(
                    u.get(icon, "graphics")?,
                    "drawRect",
                    &[
                        Number(
                            -(u.number(u.send(
                                u.class("Math")?,
                                "min",
                                &[Number(18.0), Number((u.number(width)) / (3.0))],
                            )?)),
                        ),
                        Number(-6.0),
                        u.send(
                            u.class("Math")?,
                            "min",
                            &[Number(36.0), Number(((2.0) * (u.number(width))) / (3.0))],
                        )?,
                        Number(12.0),
                    ],
                )?;
                u.send(u.get(icon, "graphics")?, "endFill", &[])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn on_option(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mut index: Value;
        let mut field = Number(0.0);
        while u.compare(field, Number(3.0), Comparison::Less) {
            u.iteration()?;
            index = Number(f64::from(u.int(u.send(
                u.at(u.get(this, "options")?, field)?,
                "indexOf",
                &[u.get(e, "currentTarget")?],
            )?)));
            if u.compare(index, Number(0.0), Comparison::GreaterEqual) {
                u.send(this, "apply", &[field, index])?;
            }
            field = Number(f64::from(u.int(Number((u.number(field)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn draw_brightness(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let x0 = Number(f64::from(u.int(u.plus(
            Number(9.0),
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (((u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "INNER")?))
                        - (18.0))
                        * (u.number(u.send(u.get(this, "choice")?, "value", &[Number(3.0)])?)))
                        / (10.0),
                )],
            )?,
        ))));
        u.send(u.path(this, &["slider", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["slider", "graphics"])?,
            "beginFill",
            &[Number(1055007.0)],
        )?;
        u.send(
            u.path(this, &["slider", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.upgrade.ReticlePanel")?, "INNER")?,
                Number(44.0),
            ],
        )?;
        u.send(u.path(this, &["slider", "graphics"])?, "endFill", &[])?;
        u.send(
            u.path(this, &["slider", "graphics"])?,
            "beginFill",
            &[Number(4543322.0)],
        )?;
        u.send(
            u.path(this, &["slider", "graphics"])?,
            "drawRect",
            &[
                Number(9.0),
                Number(19.0),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "INNER")?))
                        - (18.0),
                ),
                Number(6.0),
            ],
        )?;
        let mut i = Number(0.0);
        while u.compare(i, Number(10.0), Comparison::LessEqual) {
            u.iteration()?;
            u.send(
                u.path(this, &["slider", "graphics"])?,
                "drawRect",
                &[
                    u.plus(
                        Number(8.0),
                        u.send(
                            u.class("Math")?,
                            "round",
                            &[Number(
                                (((u.number(
                                    u.get(u.class("survarium.upgrade.ReticlePanel")?, "INNER")?,
                                )) - (18.0))
                                    * (u.number(i)))
                                    / (10.0),
                            )],
                        )?,
                    ),
                    Number(31.0),
                    Number(2.0),
                    Number(5.0),
                ],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(u.path(this, &["slider", "graphics"])?, "endFill", &[])?;
        u.send(
            u.path(this, &["slider", "graphics"])?,
            "beginFill",
            &[Number(14066525.0)],
        )?;
        u.send(
            u.path(this, &["slider", "graphics"])?,
            "drawRect",
            &[
                Number(9.0),
                Number(19.0),
                Number((u.number(x0)) - (9.0)),
                Number(6.0),
            ],
        )?;
        u.send(u.path(this, &["slider", "graphics"])?, "endFill", &[])?;
        u.send(
            u.path(this, &["slider", "graphics"])?,
            "beginFill",
            &[Number(15850410.0)],
        )?;
        u.send(
            u.path(this, &["slider", "graphics"])?,
            "drawRect",
            &[
                Number((u.number(x0)) - (7.0)),
                Number(7.0),
                Number(14.0),
                Number(30.0),
            ],
        )?;
        u.send(u.path(this, &["slider", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn on_brightness(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.truth(u.get(this, "dragStart")?) {
            return Ok(Undefined);
        }
        u.set(this, "dragStart", u.get(this, "choice")?)?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "moveBrightness")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "endBrightness")?,
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "endBrightness")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "DEACTIVATE")?,
                u.get(this, "endBrightness")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "MOUSE_LEAVE")?,
                u.get(this, "endBrightness")?,
            ],
        )?;
        u.send(this, "moveBrightness", &[e])?;
        Ok(Undefined)
    }

    fn move_brightness(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let local = u.send(
            u.get(this, "slider")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[u.get(e, "stageX")?, u.get(e, "stageY")?],
            )?],
        )?;
        let index = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(0.0),
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(10.0),
                        u.send(
                            u.class("Math")?,
                            "round",
                            &[Number(
                                (((u.number(u.get(local, "x")?)) - (9.0)) * (10.0))
                                    / ((u.number(u.get(
                                        u.class("survarium.upgrade.ReticlePanel")?,
                                        "INNER",
                                    )?)) - (18.0)),
                            )],
                        )?,
                    ],
                )?,
            ],
        )?)));
        if u.equals(
            index,
            u.send(u.get(this, "choice")?, "value", &[Number(3.0)])?,
        ) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "choice",
            u.send(u.get(this, "choice")?, "choosing", &[Number(3.0), index])?,
        )?;
        u.set(
            u.at(u.get(this, "values")?, Number(3.0))?,
            "text",
            u.send(u.get(this, "choice")?, "text", &[Number(3.0)])?,
        )?;
        u.send(this, "drawBrightness", &[])?;
        if u.equals(u.path(this, &["_current", "descriptor"])?, Number(200.0)) {
            u.send(this, "preview", &[u.get(this, "choice")?])?;
        } else {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("srp_inspect_brightness"),
                    u.path(this, &["_current", "itemId"])?,
                    index,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn end_brightness(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "dragStart")?)) {
            return Ok(Undefined);
        }
        let start = u.get(this, "dragStart")?;
        u.set(this, "dragStart", Null)?;
        if u.truth(u.get(this, "stage")?) {
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                    u.get(this, "moveBrightness")?,
                ],
            )?;
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                    u.get(this, "endBrightness")?,
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                    u.get(this, "endBrightness")?,
                ],
            )?;
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "MOUSE_LEAVE")?,
                    u.get(this, "endBrightness")?,
                ],
            )?;
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "DEACTIVATE")?,
                    u.get(this, "endBrightness")?,
                ],
            )?;
        }
        if ((start == u.get(this, "choice")?) || (!(u.truth(u.get(this, "_current")?))))
            || (!(u.truth(u.path(this, &["_current", "reticle"])?)))
        {
            return Ok(Undefined);
        }
        if !u.equals(
            u.send(start, "value", &[Number(3.0)])?,
            u.send(u.get(this, "choice")?, "value", &[Number(3.0)])?,
        ) {
            u.send(this, "save", &[u.get(this, "choice")?])?;
        } else {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[
                    u.text("srp_inspect_brightness"),
                    u.path(this, &["_current", "itemId"])?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn apply(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Number(f64::from(u.int(Value::arg(args, 0))));
        let index = Number(f64::from(u.int(Value::arg(args, 1))));

        if !(u.truth(u.get(this, "_current")?)) {
            return Ok(Undefined);
        }
        let next = u.send(u.get(this, "choice")?, "choosing", &[field, index])?;
        if next == u.get(this, "choice")? {
            return Ok(Undefined);
        }
        u.send(this, "show", &[next])?;
        u.send(this, "save", &[next])?;
        Ok(Undefined)
    }

    fn save(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let next = Value::arg(args, 0);
        if u.equals(u.path(this, &["_current", "descriptor"])?, Number(200.0)) {
            u.send(this, "preview", &[next])?;
        } else {
            u.send(
                u.class("survarium.upgrade.ReticlePanel")?,
                "send",
                &[u.path(this, &["_current", "itemId"])?, next],
            )?;
        }
        Ok(Undefined)
    }

    fn preview(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let next = Value::arg(args, 0);
        u.set(this, "choice", next)?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("srp_inspect_offer"),
                u.path(this, &["_current", "dictId"])?,
                u.send(next, "value", &[Number(0.0)])?,
                u.send(next, "value", &[Number(1.0)])?,
                u.send(next, "value", &[Number(2.0)])?,
                u.send(next, "value", &[Number(3.0)])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn send(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let next = Value::arg(args, 1);
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "itemCall",
            &[
                u.text("srp_set_reticle"),
                id,
                u.send(next, "value", &[Number(0.0)])?,
                u.send(next, "value", &[Number(1.0)])?,
                u.send(next, "value", &[Number(2.0)])?,
                u.send(next, "value", &[Number(3.0)])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_buy(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "buy", &[u.get(this, "_current")?])?;
        Ok(Undefined)
    }

    fn buy_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let ids = Value::arg(args, 0);
        if (u.truth(ids)) && (u.truth(u.get(ids, "length")?)) {
            u.send(
                u.class("survarium.upgrade.ReticlePanel")?,
                "send",
                &[
                    Number(f64::from(u.int(u.at(ids, Number(0.0))?) as u32)),
                    u.get(outer, "chosen")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn buy(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("chosen", Null)]);
        let item = Value::arg(args, 0);
        if (!(u.truth(u.get(this, "inventory")?)))
            || (!(u.truth(u.send(u.get(this, "inventory")?, "reticleOffer", &[item])?)))
        {
            return Ok(Undefined);
        }
        u.send(this, "choose", &[item])?;
        u.send(this, "endBrightness", &[])?;
        u.set(scope, "chosen", u.get(this, "choice")?)?;
        u.send(
            u.get(this, "inventory")?,
            "buyForWindow",
            &[item, u.bind(scope, buy_callback)],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WIDTH", Number(336.0))?;
        u.set(this, "INSET", Number(18.0))?;
        u.set(
            this,
            "INNER",
            Number((u.number(u.get(this, "WIDTH")?)) - ((2.0) * (u.number(u.get(this, "INSET")?)))),
        )?;
        u.set(this, "ROW", Number(105.0))?;
        u.set(
            this,
            "KEYS",
            u.list(&[
                u.text("st_srp_reticle_key_pattern"),
                u.text("st_srp_reticle_key_size"),
                u.text("st_srp_reticle_key_colour"),
                u.text("st_srp_reticle_key_brightness"),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut field: Value;
        let mut y0: Value;
        let mut shortcut: Value;
        u.set(this, "dialog", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "shortcuts", u.list(&[]))?;
        u.set(
            this,
            "buyButton",
            u.construct(
                u.class("survarium.upgrade.SightButton")?,
                &[
                    u.get(u.class("survarium.upgrade.ReticlePanel")?, "INNER")?,
                    Number(46.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "closeButton",
            u.construct(u.class("CloseButtonDef")?, &[])?,
        )?;
        u.set(
            this,
            "hint",
            u.construct(u.class("survarium.upgrade.PreviewHint")?, &[])?,
        )?;
        u.set(this, "labels", u.list(&[]))?;
        u.set(this, "values", u.list(&[]))?;
        u.set(this, "options", u.list(&[]))?;
        u.set(this, "slots", u.list(&[]))?;
        u.set(this, "slider", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "rows", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "shield", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "obscured", u.list(&[]))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "name", u.text("reticleEditor"))?;
        u.send(this, "addChild", &[u.get(this, "shield")?])?;
        u.send(this, "addChild", &[u.get(this, "dialog")?])?;
        u.send(u.get(this, "dialog")?, "addChild", &[u.get(this, "rows")?])?;
        u.set(
            this,
            "itemName",
            u.send(
                u.class("survarium.upgrade.SightButton")?,
                "field",
                &[
                    u.get(this, "dialog")?,
                    u.text("itemName"),
                    u.get(u.class("survarium.upgrade.ReticlePanel")?, "INSET")?,
                    Number(12.0),
                    Number(
                        (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "WIDTH")?))
                            - (70.0),
                    ),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "buyButton")?,
            "x",
            u.get(u.class("survarium.upgrade.ReticlePanel")?, "INSET")?,
        )?;
        u.send(
            u.get(this, "buyButton")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onBuy")?],
        )?;
        u.send(
            u.get(this, "dialog")?,
            "addChild",
            &[u.get(this, "buyButton")?],
        )?;
        u.send(
            u.get(this, "closeButton")?,
            "setActualSize",
            &[Number(36.0), Number(36.0)],
        )?;
        u.set(
            u.get(this, "closeButton")?,
            "x",
            Number(
                (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "WIDTH")?)) - (46.0),
            ),
        )?;
        u.set(u.get(this, "closeButton")?, "y", Number(10.0))?;
        u.send(
            u.get(this, "closeButton")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "close")?],
        )?;
        u.send(
            u.get(this, "dialog")?,
            "addChild",
            &[u.get(this, "closeButton")?],
        )?;
        u.send(this, "addChild", &[u.get(this, "hint")?])?;
        let mut i = Number(0.0);
        while u.compare(i, Number(2.0), Comparison::Less) {
            u.iteration()?;
            slot = u.construct(
                u.class("survarium.upgrade.SightButton")?,
                &[Number(148.0), Number(56.0)],
            )?;
            u.set(
                slot,
                "x",
                u.plus(
                    u.get(u.class("survarium.upgrade.ReticlePanel")?, "INSET")?,
                    Number((u.number(i)) * (152.0)),
                ),
            )?;
            u.set(slot, "y", Number(64.0))?;
            u.send(
                slot,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "onSlot")?],
            )?;
            u.set(u.get(slot, "caption")?, "x", Number(48.0))?;
            u.set(u.get(slot, "caption")?, "width", Number(96.0))?;
            u.send(u.get(this, "slots")?, "push", &[slot])?;
            u.send(u.get(this, "dialog")?, "addChild", &[slot])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        {
            let iteration_values =
                u.get(u.class("survarium.upgrade.ReticleChoice")?, "STEPPERS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                field = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                y0 = Number(f64::from(u.int(Number(
                    (u.number(field))
                        * (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "ROW")?)),
                ))));
                u.put(
                    u.get(this, "labels")?,
                    field,
                    u.send(
                        u.class("survarium.upgrade.SightButton")?,
                        "field",
                        &[
                            u.get(this, "rows")?,
                            u.plus(u.text("label"), field),
                            u.get(u.class("survarium.upgrade.ReticlePanel")?, "INSET")?,
                            y0,
                            Number(124.0),
                        ],
                    )?,
                )?;
                u.put(
                    u.get(this, "values")?,
                    field,
                    u.send(
                        u.class("survarium.upgrade.SightButton")?,
                        "field",
                        &[
                            u.get(this, "rows")?,
                            u.plus(u.text("value"), field),
                            u.plus(
                                u.get(u.class("survarium.upgrade.ReticlePanel")?, "INSET")?,
                                Number(128.0),
                            ),
                            y0,
                            Number(
                                (u.number(
                                    u.get(u.class("survarium.upgrade.ReticlePanel")?, "INNER")?,
                                )) - (128.0),
                            ),
                        ],
                    )?,
                )?;
                u.put(u.get(this, "options")?, field, u.list(&[]))?;
                shortcut = u.send(
                    u.class("survarium.upgrade.SightButton")?,
                    "field",
                    &[
                        u.get(this, "rows")?,
                        u.plus(u.text("key"), field),
                        u.get(u.class("survarium.upgrade.ReticlePanel")?, "INSET")?,
                        u.plus(y0, Number(79.0)),
                        u.get(u.class("survarium.upgrade.ReticlePanel")?, "INNER")?,
                    ],
                )?;
                u.put(u.get(this, "shortcuts")?, field, shortcut)?;
                u.send(
                    u.class("survarium.upgrade.SightButton")?,
                    "fit",
                    &[
                        shortcut,
                        u.text(""),
                        Number(9545650.0),
                        Number(16.0),
                        u.text("right"),
                    ],
                )?;
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "addTextField",
                    &[
                        shortcut,
                        u.at(
                            u.get(u.class("survarium.upgrade.ReticlePanel")?, "KEYS")?,
                            field,
                        )?,
                    ],
                )?;
            }
        }
        u.set(
            u.get(this, "slider")?,
            "x",
            u.get(u.class("survarium.upgrade.ReticlePanel")?, "INSET")?,
        )?;
        u.set(
            u.get(this, "slider")?,
            "y",
            u.plus(
                Number(
                    (3.0) * (u.number(u.get(u.class("survarium.upgrade.ReticlePanel")?, "ROW")?)),
                ),
                Number(33.0),
            ),
        )?;
        u.set(u.get(this, "slider")?, "buttonMode", Flag(true))?;
        u.send(
            u.get(this, "slider")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onBrightness")?,
            ],
        )?;
        u.send(u.get(this, "rows")?, "addChild", &[u.get(this, "slider")?])?;
        Ok(Undefined)
    }
}

pub mod reticle_preview {
    use super::*;
    pub const RETICLE_PREVIEW: Panel = Panel {
        name: "survarium.upgrade.ReticlePreview",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Method("badge", badge),
            Method("swatch", swatch),
            Method("cross", cross),
        ],
        instance: &[Field("mark", Kind::Reference), Method("show", show)],
        start: None,
        create: Some(build),
    };

    fn badge(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let owner0 = Value::arg(args, 0);
        let choice0 = Value::arg(args, 1);
        let x = Number(u.number(Value::arg(args, 2)));
        let y = Number(u.number(Value::arg(args, 3)));
        let diameter = Number(u.number(Value::arg(args, 4)));
        let id = u.coerce(
            args.get(5).copied().unwrap_or(u.text("reticleBadge")),
            Kind::String,
        );

        let mut lens = u.cast(
            u.send(owner0, "getChildByName", &[id])?,
            u.class("survarium.upgrade.ReticlePreview")?,
        );
        if !(u.truth(choice0)) {
            if u.truth(lens) {
                u.send(owner0, "removeChild", &[lens])?;
            }
            return Ok(Undefined);
        }
        if !(u.truth(lens)) {
            lens = u.construct(u.class("survarium.upgrade.ReticlePreview")?, &[])?;
            u.set(lens, "name", id)?;
            u.send(owner0, "addChild", &[lens])?;
        }
        u.set(lens, "x", x)?;
        u.set(lens, "y", y)?;
        u.set(
            lens,
            "scaleX",
            u.set(lens, "scaleY", Number((u.number(diameter)) / (114.0)))?,
        )?;
        u.send(lens, "show", &[choice0, Flag(true)])?;
        Ok(Undefined)
    }

    fn swatch(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let choice0 = Value::arg(args, 0);
        {
            let case_value = u.get(choice0, "colourName")?;
            let choice = if case_value == u.text("green") {
                0
            } else if case_value == u.text("blue") {
                1
            } else if case_value == u.text("yellow") {
                2
            } else if case_value == u.text("orange") {
                3
            } else if case_value == u.text("cyan") {
                4
            } else if case_value == u.text("magenta") {
                5
            } else if case_value == u.text("white") {
                6
            } else {
                7
            };
            if choice == 0 {
                return Ok(Number(f64::from(u.int(Number(7470935.0)) as u32)));
            }
            if choice <= 1 {
                return Ok(Number(f64::from(u.int(Number(5613055.0)) as u32)));
            }
            if choice <= 2 {
                return Ok(Number(f64::from(u.int(Number(16772171.0)) as u32)));
            }
            if choice <= 3 {
                return Ok(Number(f64::from(u.int(Number(16749624.0)) as u32)));
            }
            if choice <= 4 {
                return Ok(Number(f64::from(u.int(Number(4388351.0)) as u32)));
            }
            if choice <= 5 {
                return Ok(Number(f64::from(u.int(Number(16734194.0)) as u32)));
            }
            if choice <= 6 {
                return Ok(Number(f64::from(u.int(Number(16777215.0)) as u32)));
            }
        }
        Ok(Number(f64::from(u.int(Number(16732231.0)) as u32)))
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let choice0 = Value::arg(args, 0);
        let compact = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));

        let mut i: Value;
        let mut y0: Value;
        let top: Value;
        let radius: Value;
        let half_height: Value;
        let g = u.path(this, &["mark", "graphics"])?;
        let pattern = u.coerce(u.get(choice0, "patternName")?, Kind::String);
        let colour = Number(f64::from(u.int(u.send(
            u.class("survarium.upgrade.ReticlePreview")?,
            "swatch",
            &[choice0],
        )?) as u32));
        let light = Number((u.number(u.send(choice0, "value", &[Number(3.0)])?)) / (10.0));
        u.set(
            u.get(this, "mark")?,
            "alpha",
            if u.truth(compact) {
                u.plus(Number(0.72), Number((u.number(light)) * (0.28)))
            } else {
                u.plus(Number(0.35), Number((u.number(light)) * (0.65)))
            },
        )?;
        let size = Number(
            (u.number(u.send(choice0, "value", &[Number(1.0)])?))
                / (u.number(u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(1.0),
                        Number((u.number(u.send(choice0, "count", &[Number(1.0)])?)) - (1.0)),
                    ],
                )?)),
        );
        u.set(
            u.get(this, "mark")?,
            "scaleX",
            u.set(
                u.get(this, "mark")?,
                "scaleY",
                if u.truth(compact) {
                    Number((1.09) - ((0.28) * (u.number(size))))
                } else {
                    Number((1.0) - ((0.6) * (u.number(size))))
                },
            )?,
        )?;
        u.send(g, "clear", &[])?;
        u.send(
            g,
            "lineStyle",
            &[
                if u.truth(compact) {
                    Number(8.0)
                } else {
                    u.plus(Number(2.5), Number((u.number(light)) * (1.5)))
                },
                colour,
            ],
        )?;
        'choice1: {
            let case_value = pattern;
            let choice = if case_value == u.text("eotech_ring") {
                0
            } else if case_value == u.text("eotech_xr308") {
                1
            } else if case_value == u.text("ncstar_starburst") {
                2
            } else if case_value == u.text("ncstar_bullseye") {
                3
            } else if case_value == u.text("ncstar_cross") {
                4
            } else if case_value == u.text("cobra_cross") {
                5
            } else if case_value == u.text("cobra_tick") {
                6
            } else if case_value == u.text("cobra_tick_dot") {
                7
            } else if case_value == u.text("dppro_triangle") {
                8
            } else {
                9
            };
            if choice == 0 {
                u.send(g, "drawCircle", &[Number(0.0), Number(0.0), Number(25.0)])?;
                u.send(
                    u.class("survarium.upgrade.ReticlePreview")?,
                    "cross",
                    &[g, Number(25.0), Number(36.0)],
                )?;
                break 'choice1;
            }
            if choice <= 1 {
                u.send(
                    g,
                    "lineStyle",
                    &[
                        if u.truth(compact) {
                            Number(6.0)
                        } else {
                            Number(3.0)
                        },
                        colour,
                    ],
                )?;
                u.send(g, "moveTo", &[Number(-26.0), Number(-13.0)])?;
                u.send(g, "lineTo", &[Number(-14.0), Number(-13.0)])?;
                u.send(g, "moveTo", &[Number(14.0), Number(-13.0)])?;
                u.send(g, "lineTo", &[Number(26.0), Number(-13.0)])?;
                u.send(g, "moveTo", &[Number(0.0), Number(-39.0)])?;
                u.send(g, "lineTo", &[Number(0.0), Number(-27.0)])?;
                u.send(g, "lineStyle", &[])?;
                u.send(g, "beginFill", &[colour])?;
                i = Number(0.0);
                while u.compare(i, Number(4.0), Comparison::Less) {
                    u.iteration()?;
                    y0 = Number(((u.number(i)) * (16.0)) - (13.0));
                    u.send(
                        g,
                        "drawCircle",
                        &[
                            Number(0.0),
                            y0,
                            if u.truth(compact) {
                                Number(4.5)
                            } else {
                                Number(2.5)
                            },
                        ],
                    )?;
                    if u.compare(i, Number(0.0), Comparison::Greater) {
                        u.send(
                            g,
                            "drawRect",
                            &[
                                if u.equals(i, Number(2.0)) {
                                    Number(-23.0)
                                } else {
                                    Number(12.0)
                                },
                                Number((u.number(y0)) - (2.5)),
                                if u.equals(i, Number(3.0)) {
                                    Number(16.0)
                                } else {
                                    Number(11.0)
                                },
                                Number(5.0),
                            ],
                        )?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
                u.send(g, "endFill", &[])?;
                return Ok(Undefined);
            }
            if choice <= 2 {
                u.send(g, "drawCircle", &[Number(0.0), Number(0.0), Number(23.0)])?;
                break 'choice1;
            }
            if choice <= 3 {
                u.send(g, "drawCircle", &[Number(0.0), Number(0.0), Number(18.0)])?;
                u.send(
                    u.class("survarium.upgrade.ReticlePreview")?,
                    "cross",
                    &[g, Number(18.0), Number(40.0)],
                )?;
                break 'choice1;
            }
            if choice <= 4 {
                u.send(
                    u.class("survarium.upgrade.ReticlePreview")?,
                    "cross",
                    &[g, Number(16.0), Number(40.0)],
                )?;
                break 'choice1;
            }
            if choice <= 5 {
                u.send(
                    u.class("survarium.upgrade.ReticlePreview")?,
                    "cross",
                    &[g, Number(10.0), Number(35.0), Flag(false)],
                )?;
                return Ok(Undefined);
            }
            if choice <= 7 {
                top = Number(f64::from(u.int(
                    if u.equals(pattern, u.text("cobra_tick")) {
                        Number(-10.0)
                    } else {
                        if u.truth(compact) {
                            Number(14.0)
                        } else {
                            Number(10.0)
                        }
                    },
                )));
                u.send(g, "moveTo", &[Number(-23.0), u.plus(top, Number(19.0))])?;
                u.send(g, "lineTo", &[Number(0.0), top])?;
                u.send(g, "lineTo", &[Number(23.0), u.plus(top, Number(19.0))])?;
                if u.equals(pattern, u.text("cobra_tick")) {
                    return Ok(Undefined);
                }
                break 'choice1;
            }
            if choice <= 8 {
                u.send(g, "lineStyle", &[])?;
                u.send(g, "beginFill", &[colour])?;
                radius = Number(f64::from(u.int(if u.truth(compact) {
                    Number(28.0)
                } else {
                    Number(18.0)
                })));
                half_height = Number((0.84) * (u.number(radius)));
                u.send(
                    g,
                    "moveTo",
                    &[Number(0.0), Number(-(u.number(half_height)))],
                )?;
                u.send(g, "lineTo", &[radius, half_height])?;
                u.send(g, "lineTo", &[Number(-(u.number(radius))), half_height])?;
                u.send(
                    g,
                    "lineTo",
                    &[Number(0.0), Number(-(u.number(half_height)))],
                )?;
                u.send(g, "endFill", &[])?;
                return Ok(Undefined);
            }
        }
        u.send(g, "lineStyle", &[])?;
        u.send(g, "beginFill", &[colour])?;
        u.send(
            g,
            "drawCircle",
            &[
                Number(0.0),
                Number(0.0),
                if u.equals(pattern, u.text("dot")) {
                    if u.truth(compact) {
                        Number(6.0)
                    } else {
                        Number(3.0)
                    }
                } else {
                    if u.truth(compact) {
                        Number(5.0)
                    } else {
                        Number(3.5)
                    }
                },
            ],
        )?;
        u.send(g, "endFill", &[])?;
        Ok(Undefined)
    }

    fn cross(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let g = Value::arg(args, 0);
        let inner = Number(u.number(Value::arg(args, 1)));
        let outer0 = Number(u.number(Value::arg(args, 2)));
        let up = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(true))));
        u.send(g, "moveTo", &[Number(-(u.number(outer0))), Number(0.0)])?;
        u.send(g, "lineTo", &[Number(-(u.number(inner))), Number(0.0)])?;
        u.send(g, "moveTo", &[inner, Number(0.0)])?;
        u.send(g, "lineTo", &[outer0, Number(0.0)])?;
        u.send(g, "moveTo", &[Number(0.0), inner])?;
        u.send(g, "lineTo", &[Number(0.0), outer0])?;
        if u.truth(up) {
            u.send(g, "moveTo", &[Number(0.0), Number(-(u.number(inner)))])?;
            u.send(g, "lineTo", &[Number(0.0), Number(-(u.number(outer0)))])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let glass_visible = Flag(u.truth(args.first().copied().unwrap_or(Flag(true))));

        u.set(this, "mark", u.construct(u.class("Shape")?, &[])?)?;
        u.base_init(this, "Sprite", &[])?;
        u.set(
            this,
            "mouseEnabled",
            u.set(this, "mouseChildren", Flag(false))?,
        )?;
        if !(u.truth(glass_visible)) {
            u.send(this, "addChild", &[u.get(this, "mark")?])?;
            return Ok(Undefined);
        }
        let glass = u.construct(u.class("Matrix")?, &[])?;
        u.send(
            glass,
            "createGradientBox",
            &[
                Number(106.0),
                Number(106.0),
                Number(0.0),
                Number(-53.0),
                Number(-53.0),
            ],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "lineStyle",
            &[Number(2.0), Number(4215387.0)],
        )?;
        u.send(u.get(this, "graphics")?, "beginFill", &[Number(527633.0)])?;
        u.send(
            u.get(this, "graphics")?,
            "drawCircle",
            &[Number(0.0), Number(0.0), Number(56.0)],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.send(
            u.get(this, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(2307648.0)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "beginGradientFill",
            &[
                u.get(u.class("GradientType")?, "RADIAL")?,
                u.list(&[Number(2110010.0), Number(726041.0)]),
                u.list(&[Number(1.0), Number(1.0)]),
                u.list(&[Number(0.0), Number(255.0)]),
                glass,
            ],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawCircle",
            &[Number(0.0), Number(0.0), Number(51.0)],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.send(this, "addChild", &[u.get(this, "mark")?])?;
        Ok(Undefined)
    }
}

pub mod round_picker {
    use super::*;
    pub const ROUND_PICKER: Panel = Panel {
        name: "survarium.upgrade.RoundPicker",
        base: "Sprite",
        interfaces: &[],
        shared: &[Field("WIDTH", Kind::Int)],
        instance: &[
            Field("ammoLabel", Kind::Reference),
            Field("roundName", Kind::Reference),
            Field("prevRound", Kind::Reference),
            Field("nextRound", Kind::Reference),
            Method("button", button),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = u.coerce(Value::arg(args, 0), Kind::String);
        let x = Number(f64::from(u.int(Value::arg(args, 1))));

        let made = u.construct(
            u.class("survarium.upgrade.SightButton")?,
            &[Number(38.0), Number(38.0)],
        )?;
        u.set(made, "name", id)?;
        u.set(made, "x", x)?;
        u.set(made, "y", Number(8.0))?;
        u.send(this, "addChild", &[made])?;
        Ok(made)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let round = Number(f64::from(u.int(Value::arg(args, 0))));
        let rounds = Number(f64::from(u.int(Value::arg(args, 1))));

        u.send(
            u.class("survarium.upgrade.SightButton")?,
            "fit",
            &[
                u.get(this, "ammoLabel")?,
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_range_ammo")],
                )?,
                Number(14476004.0),
                Number(20.0),
            ],
        )?;
        let description = if !u.equals(round, Number(0.0)) {
            u.send(
                u.send(
                    u.class("survarium.data.ItemDescriptor")?,
                    "getItemDescriptor",
                    &[u.text("InventoryItems")],
                )?,
                "getItemDescription",
                &[round],
            )?
        } else {
            Null
        };
        u.send(
            u.class("survarium.upgrade.SightButton")?,
            "fit",
            &[
                u.get(this, "roundName")?,
                if !description.missing() {
                    u.string(u.get(description, "name")?)
                } else {
                    u.text("-")
                },
                Number(16111264.0),
                Number(19.0),
            ],
        )?;
        u.set(u.get(this, "prevRound")?, "text", u.text("<"))?;
        u.set(u.get(this, "nextRound")?, "text", u.text(">"))?;
        u.set(
            u.get(this, "prevRound")?,
            "enabled",
            u.set(
                u.get(this, "nextRound")?,
                "enabled",
                Flag(u.compare(rounds, Number(1.0), Comparison::Greater)),
            )?,
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WIDTH", Number(458.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let prefix = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_init(this, "Sprite", &[])?;
        u.set(
            this,
            "ammoLabel",
            u.send(
                u.class("survarium.upgrade.SightButton")?,
                "field",
                &[
                    this,
                    u.plus(prefix, u.text("AmmoLabel")),
                    Number(8.0),
                    Number(12.0),
                    Number(132.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "prevRound",
            u.send(
                this,
                "button",
                &[u.plus(prefix, u.text("PrevRound")), Number(146.0)],
            )?,
        )?;
        u.set(
            this,
            "roundName",
            u.send(
                u.class("survarium.upgrade.SightButton")?,
                "field",
                &[
                    this,
                    u.plus(prefix, u.text("Round")),
                    Number(190.0),
                    Number(12.0),
                    Number(224.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "nextRound",
            u.send(
                this,
                "button",
                &[u.plus(prefix, u.text("NextRound")), Number(420.0)],
            )?,
        )?;
        Ok(Undefined)
    }
}

pub mod sandbox_panel {
    use super::*;
    pub const SANDBOX_PANEL: Panel = Panel {
        name: "survarium.upgrade.SandboxPanel",
        base: "Sprite",
        interfaces: &[],
        shared: &[Field("WIDTH", Kind::Int), Field("HEIGHT", Kind::Int)],
        instance: &[
            Field("picker", Kind::Reference),
            Field("ammoLabel", Kind::Reference),
            Field("roundName", Kind::Reference),
            Field("prevRound", Kind::Reference),
            Field("nextRound", Kind::Reference),
            Field("resetButton", Kind::Reference),
            Field("goButton", Kind::Reference),
            Method("button", button),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = u.coerce(Value::arg(args, 0), Kind::String);
        let x = Number(f64::from(u.int(Value::arg(args, 1))));
        let w = Number(f64::from(u.int(Value::arg(args, 2))));

        let made = u.construct(
            u.class("survarium.upgrade.SightButton")?,
            &[w, Number(38.0)],
        )?;
        u.set(made, "name", id)?;
        u.set(made, "x", x)?;
        u.set(made, "y", Number(8.0))?;
        u.send(this, "addChild", &[made])?;
        Ok(made)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let round = Number(f64::from(u.int(Value::arg(args, 0))));
        let rounds = Number(f64::from(u.int(Value::arg(args, 1))));
        let can_go = Flag(u.truth(Value::arg(args, 2)));
        let desk = Flag(u.truth(args.get(3).copied().unwrap_or(Flag(false))));
        u.set(this, "visible", Flag(true))?;
        u.send(u.get(this, "picker")?, "show", &[round, rounds])?;
        u.set(
            u.get(this, "resetButton")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_range_reset")],
            )?,
        )?;
        u.set(
            u.get(this, "goButton")?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[if u.truth(desk) {
                    u.text("st_srp_desk_take")
                } else {
                    u.text("st_srp_range_go")
                }],
            )?,
        )?;
        u.set(u.get(this, "goButton")?, "enabled", can_go)?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WIDTH", Number(896.0))?;
        u.set(this, "HEIGHT", Number(56.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "visible", Flag(false))?;
        u.send(u.get(this, "graphics")?, "beginFill", &[Number(3424327.0)])?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.upgrade.SandboxPanel")?, "WIDTH")?,
                u.get(u.class("survarium.upgrade.SandboxPanel")?, "HEIGHT")?,
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.send(u.get(this, "graphics")?, "beginFill", &[Number(593684.0)])?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(2.0),
                Number(2.0),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.SandboxPanel")?, "WIDTH")?)) - (4.0),
                ),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.SandboxPanel")?, "HEIGHT")?))
                        - (4.0),
                ),
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.set(
            this,
            "picker",
            u.construct(
                u.class("survarium.upgrade.RoundPicker")?,
                &[u.text("sandbox")],
            )?,
        )?;
        u.send(this, "addChild", &[u.get(this, "picker")?])?;
        u.set(this, "ammoLabel", u.path(this, &["picker", "ammoLabel"])?)?;
        u.set(this, "roundName", u.path(this, &["picker", "roundName"])?)?;
        u.set(this, "prevRound", u.path(this, &["picker", "prevRound"])?)?;
        u.set(this, "nextRound", u.path(this, &["picker", "nextRound"])?)?;
        u.set(
            this,
            "resetButton",
            u.send(
                this,
                "button",
                &[u.text("sandboxReset"), Number(472.0), Number(150.0)],
            )?,
        )?;
        u.set(
            this,
            "goButton",
            u.send(
                this,
                "button",
                &[u.text("sandboxGo"), Number(628.0), Number(260.0)],
            )?,
        )?;
        Ok(Undefined)
    }
}

pub mod second_sight_panel {
    use super::*;
    pub const SECOND_SIGHT_PANEL: Panel = Panel {
        name: "survarium.upgrade.SecondSightPanel",
        base: "Sprite",
        interfaces: &[],
        shared: &[Field("WIDTH", Kind::Int), Field("HEIGHT", Kind::Int)],
        instance: &[
            Field("sideButtons", Kind::Reference),
            Field("sideLabel", Kind::Reference),
            Field("hint", Kind::Reference),
            Method("show", show),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let side = Number(f64::from(u.int(Value::arg(args, 0))));
        let sides = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut index: Value;
        let mut button: Value;
        u.set(this, "visible", Flag(true))?;
        u.send(
            u.class("survarium.upgrade.SightButton")?,
            "fit",
            &[
                u.get(this, "sideLabel")?,
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_second_sight")],
                )?,
                Number(14476004.0),
                Number(20.0),
            ],
        )?;
        u.send(
            u.class("survarium.upgrade.SightButton")?,
            "fit",
            &[
                u.get(this, "hint")?,
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_reticle_switch")],
                )?,
                Number(11845831.0),
                Number(19.0),
                u.text("right"),
            ],
        )?;
        {
            let iteration_values = u.get(u.class("survarium.upgrade.SightPlace")?, "SIDES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                index = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                button = u.at(u.get(this, "sideButtons")?, index)?;
                u.set(button, "chosen", Flag(u.equals(index, side)))?;
                u.set(
                    button,
                    "enabled",
                    Flag(!u.equals(
                        Number(f64::from(
                            u.int(sides)
                                & u.int(u.send(
                                    u.class("survarium.upgrade.SightPlace")?,
                                    "bit",
                                    &[index],
                                )?),
                        )),
                        Number(0.0),
                    )),
                )?;
                u.set(
                    button,
                    "text",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.send(
                            u.class("survarium.upgrade.SightPlace")?,
                            "labelKey",
                            &[index],
                        )?],
                    )?,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "WIDTH", Number(896.0))?;
        u.set(this, "HEIGHT", Number(56.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut side: Value;
        let mut button: Value;
        u.set(this, "sideButtons", u.list(&[]))?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "visible", Flag(false))?;
        u.send(u.get(this, "graphics")?, "beginFill", &[Number(3424327.0)])?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(u.class("survarium.upgrade.SecondSightPanel")?, "WIDTH")?,
                u.get(u.class("survarium.upgrade.SecondSightPanel")?, "HEIGHT")?,
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.send(u.get(this, "graphics")?, "beginFill", &[Number(593684.0)])?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(2.0),
                Number(2.0),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.SecondSightPanel")?, "WIDTH")?))
                        - (4.0),
                ),
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.SecondSightPanel")?, "HEIGHT")?))
                        - (4.0),
                ),
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.set(
            this,
            "sideLabel",
            u.send(
                u.class("survarium.upgrade.SightButton")?,
                "field",
                &[
                    this,
                    u.text("sideLabel"),
                    Number(8.0),
                    Number(12.0),
                    Number(142.0),
                ],
            )?,
        )?;
        u.set(
            this,
            "hint",
            u.send(
                u.class("survarium.upgrade.SightButton")?,
                "field",
                &[
                    this,
                    u.text("secondSightHint"),
                    Number(396.0),
                    Number(12.0),
                    Number(482.0),
                ],
            )?,
        )?;
        {
            let iteration_values = u.get(u.class("survarium.upgrade.SightPlace")?, "SIDES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                side = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                button = u.construct(
                    u.class("survarium.upgrade.SightButton")?,
                    &[Number(111.0), Number(38.0)],
                )?;
                u.set(button, "name", u.plus(u.text("sideButton"), side))?;
                u.set(
                    button,
                    "x",
                    u.plus(Number(156.0), Number((u.number(side)) * (113.0))),
                )?;
                u.set(button, "y", Number(8.0))?;
                u.send(this, "addChild", &[button])?;
                u.put(u.get(this, "sideButtons")?, side, button)?;
            }
        }
        Ok(Undefined)
    }
}

pub mod sight_button {
    use super::*;
    pub const SIGHT_BUTTON: Panel = Panel {
        name: "survarium.upgrade.SightButton",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[Method("field", field), Method("fit", fit)],
        instance: &[
            Field("caption", Kind::Reference),
            Field("plate", Kind::Reference),
            Field("_chosen", Kind::Boolean),
            Write("text", set_text),
            Read("chosen", get_chosen),
            Write("chosen", set_chosen),
            Write("enabled", set_enabled),
            Method("setState", set_state),
            Method("paint", paint),
        ],
        start: None,
        create: Some(build),
    };

    fn field(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let host = Value::arg(args, 0);
        let id = u.coerce(Value::arg(args, 1), Kind::String);
        let x = Number(f64::from(u.int(Value::arg(args, 2))));
        let y = Number(f64::from(u.int(Value::arg(args, 3))));
        let w = Number(f64::from(u.int(Value::arg(args, 4))));

        let label = u.construct(u.class("TextField")?, &[])?;
        u.set(label, "name", id)?;
        u.set(label, "embedFonts", Flag(true))?;
        u.set(
            label,
            "selectable",
            u.set(label, "mouseEnabled", Flag(false))?,
        )?;
        u.set(label, "x", x)?;
        u.set(label, "y", y)?;
        u.set(label, "width", w)?;
        u.set(label, "height", Number(36.0))?;
        u.send(host, "addChild", &[label])?;
        Ok(label)
    }

    fn fit(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let label = Value::arg(args, 0);
        let value = u.coerce(Value::arg(args, 1), Kind::String);
        let colour = Number(f64::from(u.int(Value::arg(args, 2)) as u32));
        let mut size = Number(f64::from(u.int(Value::arg(args, 3))));
        let align = u.coerce(
            args.get(4).copied().unwrap_or(u.text("center")),
            Kind::String,
        );

        let format = u.construct(
            u.class("TextFormat")?,
            &[u.text("Calibri"), size, colour, Flag(true)],
        )?;
        u.set(format, "align", align)?;
        u.set(label, "text", value)?;
        loop {
            u.iteration()?;
            u.set(format, "size", {
                let prior = size;
                size = Number(f64::from(u.int(Number((u.number(prior)) - 1.0))));
                prior
            })?;
            u.set(label, "defaultTextFormat", format)?;
            u.send(label, "setTextFormat", &[format])?;
            if !((u.compare(
                u.plus(u.get(label, "textWidth")?, Number(4.0)),
                u.get(label, "width")?,
                Comparison::Greater,
            )) && (u.compare(size, Number(12.0), Comparison::GreaterEqual)))
            {
                break;
            }
        }
        Ok(Undefined)
    }

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(
            u.class("survarium.upgrade.SightButton")?,
            "fit",
            &[
                u.get(this, "caption")?,
                value,
                Number(12175052.0),
                Number(20.0),
            ],
        )?;
        u.set(
            u.get(this, "caption")?,
            "height",
            u.plus(u.path(this, &["caption", "textHeight"])?, Number(4.0)),
        )?;
        u.set(
            u.get(this, "caption")?,
            "y",
            Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        ((u.number(u.get(this, "_height")?))
                            - (u.number(u.path(this, &["caption", "height"])?)))
                            / (2.0),
                    )],
                )?)) - (1.0),
            ),
        )?;
        u.send(this, "paint", &[])?;
        Ok(Undefined)
    }

    fn get_chosen(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_chosen")?)))
    }

    fn set_chosen(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_chosen", value)?;
        u.send(this, "paint", &[])?;
        Ok(Undefined)
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "survarium.buttons.ButtonClick", "enabled", value)?;
        u.send(this, "paint", &[])?;
        Ok(Undefined)
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_send(this, "survarium.buttons.ButtonClick", "setState", &[state])?;
        u.send(this, "paint", &[])?;
        Ok(Undefined)
    }

    fn paint(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!(u.truth(u.get(this, "plate")?))) || (!(u.truth(u.get(this, "caption")?))) {
            return Ok(Undefined);
        }
        let hover = Flag(u.truth({
            let test = {
                let test = Flag(u.equals(u.get(this, "_state")?, u.text("over")));
                if u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.get(this, "_state")?, u.text("release")))
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(u.get(this, "_state")?, u.text("down")))
            }
        }));
        u.set(
            u.get(this, "caption")?,
            "textColor",
            if !(u.truth(u.get(this, "enabled")?)) {
                Number(6582392.0)
            } else {
                if u.truth(u.get(this, "_chosen")?) {
                    Number(16111264.0)
                } else {
                    if u.truth(hover) {
                        Number(16777215.0)
                    } else {
                        Number(12175052.0)
                    }
                }
            },
        )?;
        u.send(u.path(this, &["plate", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["plate", "graphics"])?,
            "beginFill",
            &[if u.truth(u.get(this, "_chosen")?) {
                Number(2701120.0)
            } else {
                if u.truth(hover) {
                    Number(2438977.0)
                } else {
                    Number(1252644.0)
                }
            }],
        )?;
        u.send(
            u.path(this, &["plate", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                u.get(this, "_width")?,
                u.get(this, "_height")?,
            ],
        )?;
        u.send(u.path(this, &["plate", "graphics"])?, "endFill", &[])?;
        u.send(
            u.path(this, &["plate", "graphics"])?,
            "beginFill",
            &[if u.truth(u.get(this, "_chosen")?) {
                Number(14066525.0)
            } else {
                Number(3490891.0)
            }],
        )?;
        u.send(
            u.path(this, &["plate", "graphics"])?,
            "drawRect",
            &[
                Number(0.0),
                Number((u.number(u.get(this, "_height")?)) - (2.0)),
                u.get(this, "_width")?,
                Number(2.0),
            ],
        )?;
        u.send(u.path(this, &["plate", "graphics"])?, "endFill", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let w = Number(u.number(Value::arg(args, 0)));
        let h = Number(u.number(Value::arg(args, 1)));
        u.base_init(this, "survarium.buttons.ButtonClick", &[])?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "_originalWidth", u.set(this, "_width", w)?)?;
        u.set(this, "_originalHeight", u.set(this, "_height", h)?)?;
        u.set(this, "plate", u.construct(u.class("Shape")?, &[])?)?;
        u.send(this, "addChild", &[u.get(this, "plate")?])?;
        u.set(
            this,
            "caption",
            u.send(
                u.class("survarium.upgrade.SightButton")?,
                "field",
                &[
                    this,
                    u.text("caption"),
                    Number(6.0),
                    Number(0.0),
                    Number((u.number(w)) - (12.0)),
                ],
            )?,
        )?;
        Ok(Undefined)
    }
}

pub mod sight_place {
    use super::*;
    pub const SIGHT_PLACE: Panel = Panel {
        name: "survarium.upgrade.SightPlace",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("LEFT", Kind::Int),
            Field("RIGHT", Kind::Int),
            Field("SIDES", Kind::Reference),
            Field("LABELS", Kind::Reference),
            Method("value", value),
            Method("sideOf", side_of),
            Method("bit", bit),
            Method("labelKey", label_key),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn value(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let side = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(
            u.int(Number(f64::from(u.int(side) as u32))) as u32,
        )))
    }

    fn side_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Number(f64::from(u.int(
            if u.equals(
                value,
                Number(f64::from(u.int(u.get(this, "RIGHT")?) as u32)),
            ) {
                u.get(this, "RIGHT")?
            } else {
                u.get(this, "LEFT")?
            },
        ))))
    }

    fn bit(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let side = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(Number(f64::from(
            (1_i32).wrapping_shl(u.int(side) as u32),
        ))))))
    }

    fn label_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let side = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(u.coerce(u.at(u.get(this, "LABELS")?, side)?, Kind::String))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RIGHT", Number(1.0))?;
        u.set(
            this,
            "SIDES",
            u.list(&[u.get(this, "LEFT")?, u.get(this, "RIGHT")?]),
        )?;
        u.set(
            this,
            "LABELS",
            u.list(&[u.text("st_srp_side_left"), u.text("st_srp_side_right")]),
        )?;
        Ok(Undefined)
    }
}

pub mod upgrade_slot {
    use super::*;
    pub const UPGRADE_SLOT: Panel = Panel {
        name: "survarium.upgrade.UpgradeSlot",
        base: "scaleform.clik.controls.DragSlot",
        interfaces: &["scaleform.clik.interfaces.IListItemRenderer"],
        shared: &[Field("UPDATED", Kind::String)],
        instance: &[
            Field("_index", Kind::Uint),
            Field("_owner", Kind::Reference),
            Field("_selectable", Kind::Boolean),
            Field("_selected", Kind::Boolean),
            Field("_highlighted", Kind::Boolean),
            Field("_label", Kind::String),
            Field("_transitionMap", Kind::Reference),
            Field("patternMC", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textField", Kind::Reference),
            Field("maskSymbol", Kind::Reference),
            Field("maskSymbol2", Kind::Reference),
            Field("border", Kind::Reference),
            Field("spriteAnchor2", Kind::Reference),
            Field("selectedBorder", Kind::Reference),
            Field("btnChange", Kind::Reference),
            Field("btnDrop", Kind::Reference),
            Field("posY", Kind::Int),
            Field("startData", Kind::Reference),
            Field("_lastData", Kind::Reference),
            Field("statesHighlighted", Kind::String),
            Field("statesFilledHighlighted", Kind::String),
            Field("statesFilled", Kind::String),
            Method("setTransitionSize", set_transition_size),
            Method("onBorderResize", on_border_resize),
            Read("owner", get_owner),
            Write("owner", set_owner),
            Write("label", set_label),
            Read("selectable", get_selectable),
            Write("selectable", set_selectable),
            Read("highlighted", get_highlighted),
            Write("highlighted", set_highlighted),
            Read("selected", get_selected),
            Write("selected", set_selected),
            Read("data", get_data),
            Write("data", set_data),
            Read("index", get_index),
            Write("index", set_index),
            Method("setListData", set_list_data),
            Method("setData", set_data_2),
            Method("getLastData", get_last_data),
            Field("_kept", Kind::Boolean),
            Read("kept", get_kept),
            Write("kept", set_kept),
            Method("dropSlot", drop_slot),
            Method("handleDragStartEvent", handle_drag_start_event),
            Method("handleDragEndEvent", handle_drag_end_event),
            Method("handleDropEvent", handle_drop_event),
            Method("toString", to_string),
            Method("refreshReticle", refresh_reticle),
            Method("updateSlot", update_slot),
            Method("getStatePrefix", get_state_prefix),
            Method("setState", set_state),
            Method("configUI", config_ui),
            Method("onDropClicked", on_drop_clicked),
            Method("draw", draw),
            Method("stopFrameHandle", stop_frame_handle),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_transition_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let empty_size = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let filled_size = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let empty_side = Number(f64::from(u.int(empty_size)));
        let filled_side = Number(f64::from(u.int(filled_size)));
        let hover_grow = Number(10.0);
        let empty_y = Number((u.number(filled_side)) - ((u.number(empty_side)) / (2.0)));
        let filled_y = Number(u.number(empty_y));
        u.set(this, "posY", empty_y)?;
        let center_x = Number(37.0);
        let border_pad = Number(2.0);
        u.set(
            this,
            "_transitionMap",
            u.record(&[
                (
                    "up",
                    u.list(&[
                        u.record(&[
                            ("target", u.get(this, "maskSymbol")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", empty_y),
                                    ("width", empty_side),
                                    ("height", empty_side),
                                ]),
                            ),
                        ]),
                        u.record(&[
                            ("target", u.get(this, "border")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", empty_y),
                                    ("width", u.plus(empty_side, border_pad)),
                                    ("height", u.plus(empty_side, border_pad)),
                                ]),
                            ),
                        ]),
                    ]),
                ),
                (
                    "over",
                    u.list(&[
                        u.record(&[
                            ("target", u.get(this, "maskSymbol")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", empty_y),
                                    ("width", u.plus(empty_side, hover_grow)),
                                    ("height", u.plus(empty_side, hover_grow)),
                                ]),
                            ),
                        ]),
                        u.record(&[
                            ("target", u.get(this, "border")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", empty_y),
                                    ("width", u.add(&[empty_side, hover_grow, border_pad])),
                                    ("height", u.add(&[empty_side, hover_grow, border_pad])),
                                ]),
                            ),
                        ]),
                    ]),
                ),
                (
                    "highlighted_up",
                    u.list(&[
                        u.record(&[
                            ("target", u.get(this, "maskSymbol")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", empty_y),
                                    ("width", u.plus(empty_side, hover_grow)),
                                    ("height", u.plus(empty_side, hover_grow)),
                                ]),
                            ),
                        ]),
                        u.record(&[
                            ("target", u.get(this, "border")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", empty_y),
                                    ("width", u.add(&[empty_side, hover_grow, border_pad])),
                                    ("height", u.add(&[empty_side, hover_grow, border_pad])),
                                ]),
                            ),
                        ]),
                    ]),
                ),
                (
                    "highlighted_over",
                    u.list(&[
                        u.record(&[
                            ("target", u.get(this, "maskSymbol")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", u.plus(filled_side, hover_grow)),
                                    ("height", u.plus(filled_side, hover_grow)),
                                ]),
                            ),
                        ]),
                        u.record(&[
                            ("target", u.get(this, "border")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", u.add(&[filled_side, hover_grow, border_pad])),
                                    ("height", u.add(&[filled_side, hover_grow, border_pad])),
                                ]),
                            ),
                        ]),
                    ]),
                ),
                (
                    "filled_up",
                    u.list(&[
                        u.record(&[
                            ("target", u.get(this, "maskSymbol")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", filled_side),
                                    ("height", filled_side),
                                ]),
                            ),
                        ]),
                        u.record(&[
                            ("target", u.get(this, "border")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", u.plus(filled_side, border_pad)),
                                    ("height", u.plus(filled_side, border_pad)),
                                ]),
                            ),
                        ]),
                    ]),
                ),
                (
                    "filled_over",
                    u.list(&[
                        u.record(&[
                            ("target", u.get(this, "maskSymbol")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", filled_side),
                                    ("height", filled_side),
                                ]),
                            ),
                        ]),
                        u.record(&[
                            ("target", u.get(this, "border")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", u.plus(filled_side, border_pad)),
                                    ("height", u.plus(filled_side, border_pad)),
                                ]),
                            ),
                        ]),
                    ]),
                ),
                (
                    "highlighted_filled_up",
                    u.list(&[
                        u.record(&[
                            ("target", u.get(this, "maskSymbol")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", u.plus(filled_side, hover_grow)),
                                    ("height", u.plus(filled_side, hover_grow)),
                                ]),
                            ),
                        ]),
                        u.record(&[
                            ("target", u.get(this, "border")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", u.add(&[filled_side, hover_grow, border_pad])),
                                    ("height", u.add(&[filled_side, hover_grow, border_pad])),
                                ]),
                            ),
                        ]),
                    ]),
                ),
                (
                    "highlighted_filled_over",
                    u.list(&[
                        u.record(&[
                            ("target", u.get(this, "maskSymbol")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", u.plus(filled_side, hover_grow)),
                                    ("height", u.plus(filled_side, hover_grow)),
                                ]),
                            ),
                        ]),
                        u.record(&[
                            ("target", u.get(this, "border")?),
                            (
                                "options",
                                u.record(&[
                                    ("x", center_x),
                                    ("y", filled_y),
                                    ("width", u.add(&[filled_side, hover_grow, border_pad])),
                                    ("height", u.add(&[filled_side, hover_grow, border_pad])),
                                ]),
                            ),
                        ]),
                    ]),
                ),
            ]),
        )?;
        Ok(Undefined)
    }

    fn on_border_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let padding: Value;
        u.set(
            u.get(this, "textFieldLabel")?,
            "y",
            u.add(&[
                u.get(this, "posY")?,
                Number((u.number(u.path(this, &["maskSymbol", "height"])?)) / (2.0)),
                Number(5.0),
            ]),
        )?;
        u.set(
            u.get(this, "textField")?,
            "y",
            u.path(this, &["textFieldLabel", "y"])?,
        )?;
        u.set(
            u.get(this, "maskSymbol2")?,
            "x",
            u.path(this, &["maskSymbol", "x"])?,
        )?;
        u.set(
            u.get(this, "maskSymbol2")?,
            "y",
            u.path(this, &["maskSymbol", "y"])?,
        )?;
        u.set(
            u.get(this, "maskSymbol2")?,
            "width",
            u.path(this, &["maskSymbol", "width"])?,
        )?;
        u.set(
            u.get(this, "maskSymbol2")?,
            "height",
            u.path(this, &["maskSymbol", "height"])?,
        )?;
        if u.truth(u.get(this, "btnChange")?) {
            u.set(
                u.get(this, "btnChange")?,
                "x",
                u.add(&[
                    Number(34.0),
                    Number((u.number(u.path(this, &["maskSymbol", "width"])?)) / (2.0)),
                    Number(1.0),
                ]),
            )?;
            u.set(
                u.get(this, "btnDrop")?,
                "x",
                u.plus(u.path(this, &["btnChange", "x"])?, Number(16.0)),
            )?;
        }
        if u.truth(u.get(this, "selectedBorder")?) {
            padding = Number(f64::from(u.int(Number(5.0)) as u32));
            u.set(
                u.get(this, "selectedBorder")?,
                "width",
                u.plus(
                    u.path(this, &["maskSymbol", "width"])?,
                    Number((u.number(padding)) * (2.0)),
                ),
            )?;
            u.set(
                u.get(this, "selectedBorder")?,
                "height",
                u.plus(
                    u.path(this, &["maskSymbol", "height"])?,
                    Number((u.number(padding)) * (2.0)),
                ),
            )?;
            u.set(
                u.get(this, "selectedBorder")?,
                "x",
                Number(
                    (u.number(u.path(this, &["maskSymbol", "x"])?))
                        - ((u.number(u.path(this, &["selectedBorder", "width"])?)) / (2.0)),
                ),
            )?;
            u.set(
                u.get(this, "selectedBorder")?,
                "y",
                Number(
                    (u.number(u.path(this, &["maskSymbol", "y"])?))
                        - ((u.number(u.path(this, &["selectedBorder", "height"])?)) / (2.0)),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn get_owner(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_owner")
    }

    fn set_owner(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_owner", value)?;
        Ok(Undefined)
    }

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_label", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_selectable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_selectable")?)))
    }

    fn set_selectable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selectable", value)?;
        Ok(Undefined)
    }

    fn get_highlighted(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_highlighted")?)))
    }

    fn set_highlighted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "_highlighted")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_highlighted", value)?;
        u.send(this, "setState", &[u.text("up")])?;
        u.send(this, "invalidateState", &[])?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_selected")?)))
    }

    fn set_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selected", value)?;
        u.send(this, "setState", &[u.text("up")])?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !u.equals(u.get(this, "_data")?, value) {
            u.set(this, "_data", value)?;
        }
        u.send(this, "setState", &[u.text("up")])?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_index(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_index")?) as u32)))
    }

    fn set_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(this, "_index", value)?;
        u.set(this, "_descriptor", value)?;
        Ok(Undefined)
    }

    fn set_list_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let list_data = Value::arg(args, 0);
        u.set(this, "index", u.get(list_data, "index")?)?;
        u.set(this, "selected", u.get(list_data, "selected")?)?;
        Ok(Undefined)
    }

    fn set_data_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_data = Value::arg(args, 0);
        u.set(this, "_lastData", u.get(this, "data")?)?;
        u.set(this, "data", new_data)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[
                    u.get(u.class("survarium.upgrade.UpgradeSlot")?, "UPDATED")?,
                    Flag(true),
                ],
            )?],
        )?;
        u.set(this, "_lastData", Null)?;
        Ok(Undefined)
    }

    fn get_last_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_lastData")
    }

    fn get_kept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_kept")?)))
    }

    fn set_kept(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_kept", value)?;
        u.set(this, "dragEnabled", Flag(!(u.truth(value))))?;
        if u.truth(u.get(this, "btnDrop")?) {
            u.set(u.get(this, "btnDrop")?, "visible", {
                let test = Flag(u.truth(u.get(this, "_data")?));
                if !u.truth(test) {
                    test
                } else {
                    Flag(!(u.truth(value)))
                }
            })?;
        }
        Ok(Undefined)
    }

    fn drop_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "data")?)) {
            return Ok(Undefined);
        }
        u.send(this, "setData", &[Null])?;
        Ok(Undefined)
    }

    fn handle_drag_start_event(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "setState", &[u.text("over")])?;
        u.set(this, "content", Null)?;
        u.set(u.get(this, "textField")?, "text", u.text("  "))?;
        Ok(Undefined)
    }

    fn handle_drag_end_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !u.equals(u.get(event, "dropTarget")?, this) {
            u.send(this, "dropSlot", &[])?;
            u.send(this, "dispatchEvent", &[event])?;
        } else {
            u.set(this, "data", u.get(event, "dragData")?)?;
            if u.truth(u.get(this, "btnChange")?) {
                u.set(u.get(this, "btnChange")?, "enabled", Flag(false))?;
            }
            u.set(this, "mouseChildren", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn handle_drop_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (u.equals(u.get(this, "enabled")?, Flag(false)))
            || (u.equals(u.get(this, "highlighted")?, Flag(false)))
        {
            return Ok(Flag(false));
        }
        u.send(this, "dispatchEvent", &[event])?;
        Ok(Flag(true))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[UpgradeSlot "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn refresh_reticle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let item =
            if (u.truth(u.get(this, "_data")?)) && (u.truth(u.path(this, &["_data", "itemId"])?)) {
                u.cast(
                    u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "inventoryItem",
                        &[Number(f64::from(
                            u.int(u.path(this, &["_data", "itemId"])?) as u32,
                        ))],
                    )?,
                    u.class("survarium.data.ItemData")?,
                )
            } else {
                Null
            };
        u.send(
            u.class("survarium.upgrade.ReticlePreview")?,
            "badge",
            &[
                this,
                if u.truth(item) {
                    u.get(item, "reticle")?
                } else {
                    Null
                },
                Number(79.0),
                Number(91.0),
                Number(38.0),
            ],
        )?;
        Ok(Undefined)
    }

    fn update_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let slot_size: Value;

        u.send(this, "refreshReticle", &[])?;

        if !u.get(this, "_data")?.missing() {
            if u.truth(u.get(this, "btnChange")?) {
                u.set(u.get(this, "btnChange")?, "visible", Flag(true))?;
                u.set(
                    u.get(this, "btnDrop")?,
                    "visible",
                    Flag(!(u.truth(u.get(this, "_kept")?))),
                )?;
            }
            u.set(this, "content", u.path(this, &["_data", "icon"])?)?;
            slot_size = Number(f64::from(u.int(Number(140.0))));
            _ = Number(u.number(u.send(
                u.class("Math")?,
                "min",
                &[
                    Number(
                        (u.number(slot_size)) / (u.number(u.path(this, &["_content", "width"])?)),
                    ),
                    Number(
                        (u.number(slot_size)) / (u.number(u.path(this, &["_content", "height"])?)),
                    ),
                    Number(1.0),
                ],
            )?));
            u.set(
                u.get(this, "contentCanvas")?,
                "x",
                Number(
                    ((u.number(slot_size)) - (u.number(u.path(this, &["_content", "width"])?)))
                        / (2.0),
                ),
            )?;
            u.set(
                u.get(this, "contentCanvas")?,
                "y",
                Number(
                    ((u.number(slot_size)) - (u.number(u.path(this, &["_content", "height"])?)))
                        / (2.0),
                ),
            )?;
            if u.truth(u.get(this, "textFieldLabel")?) {
                u.set(u.get(this, "textFieldLabel")?, "text", u.text(""))?;
            }
            if (u.truth(u.get(this, "textField")?)) && (u.truth(u.get(this, "content")?)) {
                u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "fitText",
                    &[
                        u.get(this, "textField")?,
                        u.string(u.path(this, &["data", "name"])?),
                        Number((u.number(u.path(this, &["textField", "width"])?)) - (4.0)),
                    ],
                )?;
            }
        } else {
            if u.truth(u.path(this, &["border", "inner"])?) {
                u.set(u.path(this, &["border", "inner"])?, "visible", Flag(false))?;
            }
            if u.truth(u.get(this, "btnChange")?) {
                u.set(u.get(this, "btnChange")?, "visible", Flag(false))?;
                u.set(u.get(this, "btnDrop")?, "visible", Flag(false))?;
            }
            u.set(this, "content", Null)?;
            if u.truth(u.get(this, "textField")?) {
                u.set(
                    u.get(this, "textField")?,
                    "defaultTextFormat",
                    u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
                )?;
                u.set(u.get(this, "textField")?, "text", u.text("  "))?;
            }
            if u.truth(u.get(this, "textFieldLabel")?) {
                u.set(
                    u.get(this, "textFieldLabel")?,
                    "text",
                    u.get(this, "_label")?,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn get_state_prefix(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_highlighted")?) {
            return Ok(u.coerce(
                if !(u.truth(u.get(this, "_data")?)) {
                    u.get(this, "statesHighlighted")?
                } else {
                    u.get(this, "statesFilledHighlighted")?
                },
                Kind::String,
            ));
        }
        if u.truth(u.get(this, "_data")?) {
            return Ok(u.coerce(u.get(this, "statesFilled")?, Kind::String));
        }
        Ok(u.text(""))
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);

        let frame_label: Value;
        u.set(this, "_state", state)?;
        let states = u.at(u.get(this, "_stateMap")?, state)?;
        let prefix = u.coerce(u.send(this, "getStatePrefix", &[])?, Kind::String);
        if (states.missing()) || (u.equals(u.get(states, "length")?, Number(0.0))) {
            return Ok(Undefined);
        }
        let state_count = Number(f64::from(u.int(u.get(states, "length")?) as u32));
        let i = Number(0.0);

        if u.compare(i, state_count, Comparison::Less) {
            u.iteration()?;
            frame_label = u.coerce(u.plus(prefix, u.at(states, i)?), Kind::String);
            u.set(this, "_newFrame", frame_label)?;
            u.send(this, "invalidateState", &[])?;
            return Ok(Undefined);
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.DragSlot", "configUI", &[])?;
        u.set(this, "mouseChildren", Flag(true))?;
        if u.truth(u.get(this, "selectedBorder")?) {
            u.set(u.get(this, "selectedBorder")?, "visible", Flag(false))?;
        }
        if u.truth(u.get(this, "btnDrop")?) {
            u.send(
                u.get(this, "btnDrop")?,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "onDropClicked")?],
            )?;
        }
        if (u.truth(u.get(this, "border")?)) && (u.truth(u.path(this, &["border", "inner"])?)) {
            u.set(u.path(this, &["border", "inner"])?, "alpha", Number(0.7))?;
            u.set(u.path(this, &["border", "inner"])?, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }

    fn on_drop_clicked(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_kept")?)) {
            u.send(this, "dropSlot", &[])?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let transitions: Value;
        let mut i: Value;
        let mut transition: Value;
        let mut target: Value;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateSlot", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            u.set(this, "mouseChildren", Flag(true))?;
            if u.truth(u.get(this, "btnChange")?) {
                u.set(u.get(this, "btnChange")?, "enabled", Flag(true))?;
            }
            if u.truth(u.at(u.get(this, "_transitionMap")?, u.get(this, "_newFrame")?)?) {
                transitions = u.at(u.get(this, "_transitionMap")?, u.get(this, "_newFrame")?)?;
                i = Number(0.0);

                while u.compare(i, u.get(transitions, "length")?, Comparison::Less) {
                    u.iteration()?;
                    transition = u.at(transitions, i)?;
                    target = u.get(transition, "target")?;
                    if u.truth(target) {
                        if target == u.get(this, "border")? {
                            u.send(
                                this,
                                "addEventListener",
                                &[
                                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                                    u.get(this, "onBorderResize")?,
                                ],
                            )?;
                            u.set(
                                u.get(transition, "options")?,
                                "onComplete",
                                u.get(this, "stopFrameHandle")?,
                            )?;
                        }
                        u.send(
                            u.class("com.greensock.TweenLite")?,
                            "killTweensOf",
                            &[target],
                        )?;
                        u.set(
                            u.get(transition, "options")?,
                            "ease",
                            u.get(u.class("com.greensock.easing.Back")?, "easeOut")?,
                        )?;
                        u.send(
                            u.class("com.greensock.TweenLite")?,
                            "to",
                            &[target, Number(0.2), u.get(transition, "options")?],
                        )?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
                u.set(this, "_newFrame", Null)?;
            }
        }
        Ok(Undefined)
    }

    fn stop_frame_handle(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onBorderResize")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "UPDATED", u.text("updated"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_selectable", Flag(true))?;
        u.set(this, "_label", u.text(""))?;
        u.set(this, "statesHighlighted", u.text("highlighted_"))?;
        u.set(
            this,
            "statesFilledHighlighted",
            u.text("highlighted_filled_"),
        )?;
        u.set(this, "statesFilled", u.text("filled_"))?;
        u.base_init(this, "scaleform.clik.controls.DragSlot", &[])?;
        u.set(
            this,
            "_stateMap",
            u.record(&[
                ("up", u.list(&[u.text("up")])),
                ("over", u.list(&[u.text("over")])),
                ("out", u.list(&[u.text("up")])),
                ("down", u.list(&[u.text("up")])),
                ("disabled", u.list(&[u.text("up")])),
            ]),
        )?;
        u.set(this, "_newFrame", u.text("up"))?;
        u.set(u.get(this, "patternMC")?, "alpha", Number(0.5))?;
        u.send(this, "setTransitionSize", &[Number(45.0), Number(74.0)])?;
        let anchor = u.cast(
            u.send(this, "getChildByName", &[u.text("spriteAnchor")])?,
            u.class("MovieClip")?,
        );
        if (u.truth(anchor)) && (u.truth(u.get(this, "contentCanvas")?)) {
            u.set(this, "contentCanvas", u.construct(u.class("Sprite")?, &[])?)?;
            u.send(anchor, "addChild", &[u.get(this, "contentCanvas")?])?;
            if u.equals(u.get(anchor, "x")?, Number(-30.0)) {
                {
                    let target_obj = anchor;
                    u.set(
                        target_obj,
                        "x",
                        Number((u.number(u.get(target_obj, "x")?)) - (9.0)),
                    )?
                };
                {
                    let target_obj = anchor;
                    u.set(
                        target_obj,
                        "y",
                        Number((u.number(u.get(target_obj, "y")?)) - (7.0)),
                    )?
                };
                u.set(u.get(this, "patternMC")?, "y", Number(19.0))?;
            } else {
                u.set(u.get(this, "patternMC")?, "y", Number(33.0))?;
            }
            u.set(u.get(this, "patternMC")?, "x", Number(-17.0))?;
            u.set(
                u.get(this, "patternMC")?,
                "width",
                u.set(u.get(this, "patternMC")?, "height", Number(140.0))?,
            )?;
            u.set(
                u.get(this, "patternMC")?,
                "mask",
                u.get(this, "maskSymbol2")?,
            )?;
            u.set(anchor, "mask", u.get(this, "maskSymbol")?)?;
            u.send(
                this,
                "setChildIndex",
                &[u.get(this, "textField")?, Number(0.0)],
            )?;
        }
        u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "textFieldLabel")?, "mouseEnabled", Flag(false))?;
        {
            let target_obj = anchor;
            u.set(
                target_obj,
                "y",
                u.plus(u.get(target_obj, "y")?, Number(13.0)),
            )?
        };
        Ok(Undefined)
    }
}

pub mod upgrade_window {
    use super::*;
    pub const UPGRADE_WINDOW: Panel = Panel {
        name: "survarium.upgrade.UpgradeWindow",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("_itemsAgreements", Kind::Reference),
            Field("attachmentPairs", Kind::Reference),
            Field("ownCamouflages", Kind::Reference),
            Field("skinHosts", Kind::Reference),
            Field("_moduleSlots", Kind::Reference),
            Field("_secondSights", Kind::Reference),
            Field("stockScopes", Kind::Reference),
            Field("instance", Kind::Reference),
            Field("hostDictId", Kind::Int),
            Field("textSizes", Kind::Reference),
            Field("PART_FIRST", Kind::Int),
            Field("PART_LAST", Kind::Int),
            Field("PAIRED_MAG", Kind::Int),
            Field("_partBlocks", Kind::Reference),
            Method("partBlocks", part_blocks),
            Method("addPartBlock", add_part_block),
            Method("itemName", item_name),
            Method("cardBlock", card_block),
            Method("fitted", fitted),
            Field("SHOW_CARD", Kind::String),
            Field("HIDE_CARD", Kind::String),
            Field("PAGE_ATTACHMENTS", Kind::Int),
            Field("PAGE_APPEARANCE", Kind::Int),
            Field("TITLE_WIDTH", Kind::Number),
            Field("TITLE_WIDTH_BETWEEN_ARROWS", Kind::Number),
            Field("PAGE_PREV_X", Kind::Number),
            Field("PAGE_NEXT_X", Kind::Number),
            Field("PAGE_ARROW_Y", Kind::Number),
            Field("SEPARATOR_Y", Kind::Number),
            Field("SEPARATOR_MAX_HEIGHT", Kind::Number),
            Field("WEAPON_DECALS", Kind::Int),
            Field("HELMET_DECALS", Kind::Int),
            Field("DESK_BUTTON_ROW", Kind::Number),
            Field("ROWS", Kind::Int),
            Field("ROW_STEPS", Kind::Int),
            Field("NEXT_SLOT", Kind::Number),
            Field("ATTACHMENTS_BOTTOM", Kind::Number),
            Field("ATTACHMENTS_MIN_GAP", Kind::Number),
            Field("SQUARE_LEFT", Kind::Number),
            Field("SQUARE_TOP", Kind::Number),
            Field("SQUARE_SIZE", Kind::Number),
            Field("LABEL_BOTTOM", Kind::Number),
            Method("addCompatibility", add_compatibility),
            Method("isCamouflage", is_camouflage),
            Method("isOwnCamouflage", is_own_camouflage),
            Method("hasCamouflageSlot", has_camouflage_slot),
            Method("camouflageGoesOn", camouflage_goes_on),
            Method("isWeaponCategory", is_weapon_category),
            Method("attachmentSlot", attachment_slot),
            Method("filterCategory", filter_category),
            Method("hasAttachments", has_attachments),
            Method("secondSightsOf", second_sights_of),
            Method("secondSightSides", second_sight_sides),
            Method("takesSecondSight", takes_second_sight),
            Method("slotTakes", slot_takes),
            Method("takesSlot", takes_slot),
            Method("isUpgradeable", is_upgradeable),
            Method("hasAppearance", has_appearance),
            Method("listsItem", lists_item),
            Method("offersToBuy", offers_to_buy),
            Method("fits", fits),
            Method("pairFits", pair_fits),
            Method("weaponsFor", weapons_for),
            Method("greyed", greyed),
            Method("attach", attach),
            Method("openWeapon", open_weapon),
            Method("nearSlot", near_slot),
            Method("buyAttachment", buy_attachment),
            Method("kitUpgrades", kit_upgrades),
            Method("kitEntry", kit_entry),
            Method("inventoryItemOf", inventory_item_of),
            Method("inventoryItem", inventory_item),
            Method("kitWeapons", kit_weapons),
            Method("wearers", wearers),
            Method("attachedIn", attached_in),
            Method("secondSightSide", second_sight_side),
            Field("_stats", Kind::Reference),
            Method("attachmentStats", attachment_stats),
            Method("withFitted", with_fitted),
            Method("attachedScope", attached_scope),
            Method("fitText", fit_text),
            Method("getPair", get_pair),
            Method("columnRight", column_right),
            Method("columnTop", column_top),
            Method("savedFit", saved_fit),
            Read("sandboxOpen", get_sandbox_open),
            Method("sandboxTakes", sandbox_takes),
            Method("sandboxLists", sandbox_lists),
            Method("kitRound", kit_round),
        ],
        instance: &[
            Field("item_compare", Kind::Any),
            Field("infoDescr", Kind::Reference),
            Field("btnAccept", Kind::Reference),
            Field("btnCancel", Kind::Reference),
            Field("acceptDecalPosition", Kind::Reference),
            Field("cancelDecalPosition", Kind::Reference),
            Field("decalControl", Kind::Reference),
            Field("container", Kind::Reference),
            Field("infoContainer", Kind::Reference),
            Field("dropSlots", Kind::Reference),
            Field("decalSlot1", Kind::Reference),
            Field("decalSlot2", Kind::Reference),
            Field("decalSlot", Kind::Reference),
            Field("camoSlot", Kind::Reference),
            Field("muzzleSlot", Kind::Reference),
            Field("gripSlot", Kind::Reference),
            Field("secondSightSlot", Kind::Reference),
            Field("previewHint", Kind::Reference),
            Field("placement", Kind::Reference),
            Field("partSlots", Kind::Reference),
            Method("inTheWay", in_the_way),
            Method("heldIn", held_in),
            Method("blockedWhy", blocked_why),
            Method("keepNeededParts", keep_needed_parts),
            Field("_slotAgreements", Kind::Reference),
            Field("_upgrades", Kind::Reference),
            Field("_data", Kind::Reference),
            Field("_slots", Kind::Reference),
            Field("_inventory", Kind::Reference),
            Field("_iconContainerBig", Kind::Reference),
            Field("_selectedItem", Kind::Reference),
            Field("_hasChanges", Kind::Boolean),
            Field("editData", Kind::Reference),
            Field("cardItem", Kind::Reference),
            Field("cardSlot", Kind::Reference),
            Field("_slotPlaces", Kind::Reference),
            Field("_page", Kind::Int),
            Field("_attachmentSlots", Kind::Reference),
            Field("_hasAppearance", Kind::Boolean),
            Field("_openOn", Kind::Int),
            Field("_pagePrev", Kind::Reference),
            Field("_pageNext", Kind::Reference),
            Field("_separator", Kind::Reference),
            Field("_frameArt", Kind::Reference),
            Field("_frameHeight", Kind::Number),
            Field("_footerYs", Kind::Reference),
            Field("_footer", Kind::Reference),
            Field("_footerHeight", Kind::Number),
            Field("_rowHeight", Kind::Number),
            Field("_scroll", Kind::Reference),
            Field("_rowLayer", Kind::Reference),
            Field("_rowMask", Kind::Reference),
            Field("_scrollTween", Kind::Reference),
            Field("_attachmentsExtra", Kind::Number),
            Field("_moving", Kind::Boolean),
            Field("_chosenSlot", Kind::Reference),
            Field("_buying", Kind::Reference),
            Field("_side", Kind::Int),
            Field("_sandbox", Kind::Reference),
            Field("sandboxPanel", Kind::Reference),
            Field("deskTake", Kind::Reference),
            Field("rangeStrip", Kind::Reference),
            Field("_rangeItem", Kind::Uint),
            Field("_rangeRounds", Kind::Reference),
            Field("_rangeRound", Kind::Int),
            Field("_nothingFits", Kind::Reference),
            Write("x", set_x),
            Write("y", set_y),
            Method("setInventory", set_inventory),
            Method("onDrag", on_drag),
            Method("exitDecalEdit", exit_decal_edit),
            Method("setItemData", set_item_data),
            Method("getItemId", get_item_id),
            Method("setData", set_data),
            Method("previewReticles", preview_reticles),
            Method("updateData", update_data),
            Method("itemUpdated", item_updated),
            Method("keepHeldAttachments", keep_held_attachments),
            Method("weaponAttachmentSlots", weapon_attachment_slots),
            Method("hidePartSlots", hide_part_slots),
            Method("labelPartSlots", label_part_slots),
            Method("sizePane", size_pane),
            Method("wheelAttachments", wheel_attachments),
            Method("interruptScroll", interrupt_scroll),
            Method("finishScroll", finish_scroll),
            Method("snapScroll", snap_scroll),
            Method("scrollToRow", scroll_to_row),
            Method("scrollDone", scroll_done),
            Method("onAttachmentScroll", on_attachment_scroll),
            Method("showAttachmentRows", show_attachment_rows),
            Method("revealAttachment", reveal_attachment),
            Method("placeWeaponSlots", place_weapon_slots),
            Method("onSideButton", on_side_button),
            Method("fittedAttachment", fitted_attachment),
            Read("reticleSlots", get_reticle_slots),
            Method("showPlacement", show_placement),
            Method("placeSlot", place_slot),
            Method("restoreSlots", restore_slots),
            Method("showPage", show_page),
            Method("armourDecals", armour_decals),
            Method("weaponDecals", weapon_decals),
            Method("showTitle", show_title),
            Method("onPageArrow", on_page_arrow),
            Method("addPageArrow", add_page_arrow),
            Method("cleanSlots", clean_slots),
            Method("setItemsCompatibility", set_items_compatibility),
            Method("setSlotsRestrictions", set_slots_restrictions),
            Method("selectAgeements", select_ageements),
            Method("takes", takes),
            Method("holdsHere", holds_here),
            Method("slotFor", slot_for),
            Method("deselectAgeements", deselect_ageements),
            Method("closePopup", close_popup),
            Method("acceptChangesItem", accept_changes_item),
            Method("create_item", create_item),
            Method("configDecalSlot", config_decal_slot),
            Method("configUI", config_ui),
            Method("onItemMouseClicked", on_item_mouse_clicked),
            Method("attachmentFilter", attachment_filter),
            Method("weaponSlotCategory", weapon_slot_category),
            Method("addAttachmentSlot", add_attachment_slot),
            Method("setScaleMode", set_scale_mode),
            Method("onCancelDecalPosition", on_cancel_decal_position),
            Method("onAcceptDecalPosition", on_accept_decal_position),
            Method("lockControls", lock_controls),
            Method("onItemClicked", on_item_clicked),
            Method("onLocal", on_local),
            Method("onMouseItemClick", on_mouse_item_click),
            Method("dropElement", drop_element),
            Method("onItemOut", on_item_out),
            Method("onItemOver", on_item_over),
            Method("onItemUpdated", on_item_updated),
            Method("holds", holds),
            Method("onItemDropped", on_item_dropped),
            Method("buyInto", buy_into),
            Method("boughtTold", bought_told),
            Method("put", put),
            Method("openSandbox", open_sandbox),
            Method("sandboxFor", sandbox_for),
            Method("endSandbox", end_sandbox),
            Method("showSandbox", show_sandbox),
            Method("sandboxSlotData", sandbox_slot_data),
            Method("sandboxPick", sandbox_pick),
            Method("sandboxPut", sandbox_put),
            Method("sandboxGo", sandbox_go),
            Method("rangeOffered", range_offered),
            Method("showRangeStrip", show_range_strip),
            Method("rangeGo", range_go),
            Method("rangeText", range_text),
            Read("rangeRound", get_range_round),
            Method("onRangeGo", on_range_go),
            Method("onRangeRound", on_range_round),
            Method("sandboxReset", sandbox_reset),
            Read("sandbox", get_sandbox),
            Method("onSandboxRound", on_sandbox_round),
            Method("onSandboxReset", on_sandbox_reset),
            Method("onSandboxGo", on_sandbox_go),
            Method("showSandboxPanel", show_sandbox_panel),
            Method("showNothingFits", show_nothing_fits),
            Method("completeRelocate", complete_relocate),
            Method("acceptChanges", accept_changes),
            Method("cancelChanges", cancel_changes),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn part_blocks(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let base = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut row: Value;

        if !(u.truth(u.get(this, "_partBlocks")?)) {
            u.set(
                this,
                "_partBlocks",
                u.construct(u.class("Dictionary")?, &[])?,
            )?;
            {
                let iteration_values =
                    u.get(u.class("survarium.data.PartExcludes")?, "excludes")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    u.send(this, "addPartBlock", &[row, Flag(false)])?;
                }
            }
            {
                let iteration_values = u.get(u.class("survarium.data.PartExcludes")?, "needs")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    u.send(this, "addPartBlock", &[row, Flag(true)])?;
                }
            }
        }
        Ok(if u.truth(u.at(u.get(this, "_partBlocks")?, base)?) {
            u.cast(u.at(u.get(this, "_partBlocks")?, base)?, u.class("Array")?)
        } else {
            u.list(&[])
        })
    }

    fn add_part_block(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Value::arg(args, 0);
        let needs = Flag(u.truth(Value::arg(args, 1)));
        if !(u.truth(u.at(u.get(this, "_partBlocks")?, u.get(row, "set")?)?)) {
            u.put(u.get(this, "_partBlocks")?, u.get(row, "set")?, u.list(&[]))?;
        }
        u.send(
            u.at(u.get(this, "_partBlocks")?, u.get(row, "set")?)?,
            "push",
            &[u.record(&[
                ("part", Number(f64::from(u.int(u.get(row, "part")?)))),
                ("thing", Number(f64::from(u.int(u.get(row, "thing")?)))),
                ("slot", Number(f64::from(u.int(u.get(row, "slot")?)))),
                ("needs", needs),
            ])],
        )?;
        Ok(Undefined)
    }

    fn in_the_way(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0))));
        let dict_id = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut block: Value;
        let mut part_slot: Value;
        let mut worn: Value;
        let mut held: Value;

        if !(u.truth(u.send(
            u.class("survarium.item.WeaponParts")?,
            "hasSlots",
            &[u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?],
        )?)) {
            return Ok(Null);
        }
        if ((u.compare(
            slot,
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PART_FIRST")?,
            Comparison::GreaterEqual,
        )) && (u.get(this, "_sandbox")?.missing()))
            && (u.truth(u.get(
                u.class("survarium.player.LocalPlayerProfile")?,
                "kitsLocked",
            )?))
        {
            return Ok(u.coerce(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_parts_locked")],
                )?,
                Kind::String,
            ));
        }
        {
            let iteration_values = u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "partBlocks",
                &[u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?],
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                block = u.at(iteration_values, key_of)?;
                part_slot = Number(f64::from(u.int(u.send(
                    u.class("survarium.item.WeaponParts")?,
                    "slotOf",
                    &[u.get(block, "part")?],
                )?)));
                worn = Flag(u.equals(u.send(this, "heldIn", &[part_slot])?, u.get(block, "part")?));
                held = Flag(u.equals(
                    u.send(this, "heldIn", &[u.get(block, "slot")?])?,
                    u.get(block, "thing")?,
                ));
                if u.truth(u.get(block, "needs")?) {
                    if (((u.equals(slot, part_slot))
                        && (!u.equals(dict_id, u.get(block, "part")?)))
                        && (u.truth(worn)))
                        && (u.truth(held))
                    {
                        return Ok(u.coerce(
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "format",
                                &[
                                    if u.equals(dict_id, Number(0.0)) {
                                        u.text("st_srp_stays_with")
                                    } else {
                                        u.text("st_srp_not_with")
                                    },
                                    u.send(
                                        u.class("survarium.upgrade.UpgradeWindow")?,
                                        "itemName",
                                        &[u.get(block, "thing")?],
                                    )?,
                                ],
                            )?,
                            Kind::String,
                        ));
                    }
                } else if (((u.equals(dict_id, u.get(block, "part")?))
                    && (u.equals(slot, part_slot)))
                    && (!(u.truth(worn))))
                    && (u.truth(held))
                {
                    return Ok(u.coerce(
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "format",
                            &[
                                u.text("st_srp_not_with"),
                                u.send(
                                    u.class("survarium.upgrade.UpgradeWindow")?,
                                    "itemName",
                                    &[u.get(block, "thing")?],
                                )?,
                            ],
                        )?,
                        Kind::String,
                    ));
                } else if ((u.equals(dict_id, u.get(block, "thing")?))
                    && (u.equals(slot, u.get(block, "slot")?)))
                    && (u.truth(worn))
                {
                    return Ok(u.coerce(
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "format",
                            &[
                                u.text("st_srp_not_with"),
                                u.send(
                                    u.class("survarium.upgrade.UpgradeWindow")?,
                                    "itemName",
                                    &[u.get(block, "part")?],
                                )?,
                            ],
                        )?,
                        Kind::String,
                    ));
                }
            }
        }
        Ok(Null)
    }

    fn held_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut shown: Value;
        let item: Value;

        if !u.get(this, "_sandbox")?.missing() {
            return Ok(Number(f64::from(u.int(u.send(
                u.get(this, "_sandbox")?,
                "dictIn",
                &[slot],
            )?))));
        }
        {
            let iteration_values = u.get(this, "_slots")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                shown = u.at(iteration_values, key_of)?;
                if (u.equals(u.get(shown, "index")?, slot)) && (u.truth(u.get(shown, "data")?)) {
                    item = u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "inventoryItem",
                        &[Number(f64::from(
                            u.int(u.path(shown, &["data", "itemId"])?) as u32,
                        ))],
                    )?;
                    return Ok(Number(f64::from(u.int(if u.truth(item) {
                        Number(f64::from(u.int(u.get(item, "dictId")?)))
                    } else {
                        Number(0.0)
                    }))));
                }
            }
        }
        Ok(Number(0.0))
    }

    fn item_name(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));

        let description = u.send(
            u.send(
                u.class("survarium.data.ItemDescriptor")?,
                "getItemDescriptor",
                &[u.text("InventoryItems")],
            )?,
            "getItemDescription",
            &[dict_id],
        )?;
        Ok(u.coerce(
            if u.truth(description) {
                u.string(u.get(description, "name")?)
            } else {
                u.string(dict_id)
            },
            Kind::String,
        ))
    }

    fn blocked_why(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let mut slot: Value;

        let mut reason: Value;

        let mut why = Null;

        {
            let iteration_values = u.get(this, "_slots")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                if !(u.truth(u.send(
                    this,
                    "holdsHere",
                    &[
                        slot,
                        Number(f64::from(u.int(u.get(item, "category")?))),
                        Number(f64::from(u.int(u.get(item, "dictId")?))),
                    ],
                )?)) {
                    continue;
                }
                reason = u.coerce(
                    u.send(
                        this,
                        "inTheWay",
                        &[
                            u.get(slot, "index")?,
                            Number(f64::from(u.int(u.get(item, "dictId")?))),
                        ],
                    )?,
                    Kind::String,
                );
                if reason.missing() {
                    return Ok(Null);
                }
                why = u.coerce(reason, Kind::String);
            }
        }
        Ok(u.coerce(why, Kind::String))
    }

    fn card_block(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        if (((!(u.truth(u.get(this, "instance")?)))
            || (!(u.truth(u.path(this, &["instance", "visible"])?))))
            || (u.compare(u.get(this, "hostDictId")?, Number(0.0), Comparison::Less)))
            || (!(u.truth(item)))
        {
            return Ok(Null);
        }
        let slot = u.path(this, &["instance", "cardSlot"])?;
        if ((u.truth(slot)) && (u.truth(u.get(slot, "data")?)))
            && (u.equals(
                Number(f64::from(u.int(u.path(slot, &["data", "itemId"])?) as u32)),
                Number(f64::from(u.int(u.get(item, "itemId")?) as u32)),
            ))
        {
            return Ok(u.coerce(
                u.send(
                    u.get(this, "instance")?,
                    "inTheWay",
                    &[u.get(slot, "index")?, Number(0.0)],
                )?,
                Kind::String,
            ));
        }
        Ok(u.coerce(
            if u.truth(u.path(this, &["instance", "_chosenSlot"])?) {
                u.send(
                    u.get(this, "instance")?,
                    "inTheWay",
                    &[
                        u.path(this, &["instance", "_chosenSlot", "index"])?,
                        Number(f64::from(u.int(u.get(item, "dictId")?))),
                    ],
                )?
            } else {
                u.send(u.get(this, "instance")?, "blockedWhy", &[item])?
            },
            Kind::String,
        ))
    }

    fn keep_needed_parts(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;

        {
            let iteration_values = u.get(this, "partSlots")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                u.set(slot, "kept", {
                    let test = Flag(u.truth(u.get(slot, "data")?));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(
                            !u.send(this, "inTheWay", &[u.get(slot, "index")?, Number(0.0)])?
                                .missing(),
                        )
                    }
                })?;
            }
        }
        Ok(Undefined)
    }

    fn fitted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let mut part: Value;

        let mut held: Value;
        let upgrades = u.send(
            this,
            "kitUpgrades",
            &[
                u.cast(u.get(item, "upgrades")?, u.class("Array")?),
                Number(f64::from(u.int(u.get(item, "secondSightItem")?) as u32)),
            ],
        )?;
        if !(u.truth(u.get(item, "parts")?)) {
            return Ok(upgrades);
        }

        let mut slot = Number(f64::from(u.int(u.get(this, "PART_FIRST")?)));
        while u.compare(slot, u.get(this, "PART_LAST")?, Comparison::LessEqual) {
            u.iteration()?;
            held = Number(f64::from(u.int(u.send(
                u.get(item, "parts")?,
                "inSlot",
                &[slot],
            )?)));
            part = if !u.equals(held, Number(0.0)) {
                u.send(this, "inventoryItemOf", &[held])?
            } else {
                Null
            };
            if u.truth(part) {
                u.send(
                    upgrades,
                    "push",
                    &[u.record(&[
                        (
                            "id",
                            Number(f64::from(u.int(u.get(part, "itemId")?) as u32)),
                        ),
                        ("param", slot),
                    ])],
                )?;
            }
            slot = Number(f64::from(u.int(Number((u.number(slot)) + 1.0))));
        }
        Ok(upgrades)
    }

    fn add_compatibility(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let scope_dict_id = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut attachments: Value;
        let mut weapons: Value;

        let host: Value;

        let camouflage = Number(f64::from(u.int(
            if u.truth(u.send(this, "isCamouflage", &[scope_dict_id])?) {
                scope_dict_id
            } else {
                if u.truth(u.send(this, "isCamouflage", &[weapon_dict_id])?) {
                    weapon_dict_id
                } else {
                    Number(-1.0)
                }
            },
        )));
        if u.compare(camouflage, Number(0.0), Comparison::GreaterEqual) {
            weapons = u.cast(
                u.at(u.get(this, "ownCamouflages")?, camouflage)?,
                u.class("Array")?,
            );
            if !(u.truth(weapons)) {
                weapons = u.construct(u.class("Array")?, &[])?;
                u.put(u.get(this, "ownCamouflages")?, camouflage, weapons)?;
            }
            host = Number(f64::from(u.int(if u.equals(camouflage, scope_dict_id) {
                weapon_dict_id
            } else {
                scope_dict_id
            })));
            u.send(weapons, "push", &[host])?;
            u.put(u.get(this, "skinHosts")?, host, Flag(true))?;
            return Ok(Flag(true));
        }
        if u.compare(
            u.send(this, "attachmentSlot", &[scope_dict_id])?,
            Number(0.0),
            Comparison::GreaterEqual,
        ) {
            attachments = u.cast(
                u.at(u.get(this, "attachmentPairs")?, weapon_dict_id)?,
                u.class("Array")?,
            );
            if !(u.truth(attachments)) {
                attachments = u.construct(u.class("Array")?, &[])?;
                u.put(u.get(this, "attachmentPairs")?, weapon_dict_id, attachments)?;
            }
            if u.equals(
                u.send(attachments, "indexOf", &[scope_dict_id])?,
                Number(-1.0),
            ) {
                u.send(attachments, "push", &[scope_dict_id])?;
            }
            return Ok(Flag(true));
        }
        if ((((u.equals(scope_dict_id, Number(69.0))) || (u.equals(scope_dict_id, Number(304.0))))
            || (u.equals(scope_dict_id, Number(362.0))))
            || (u.equals(scope_dict_id, Number(2206.0))))
            || (u.equals(scope_dict_id, Number(2207.0)))
        {
            u.put(u.get(this, "stockScopes")?, weapon_dict_id, scope_dict_id)?;
            return Ok(Flag(true));
        }
        Ok(Flag(false))
    }

    fn is_camouflage(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));

        let items = u.send(
            u.class("survarium.data.ItemDescriptor")?,
            "getItemDescriptor",
            &[u.text("InventoryItems")],
        )?;
        Ok(Flag(u.truth({
            let test = Flag(u.truth(items));
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.send(items, "categoryOf", &[dict_id])?, Number(25.0)))
            }
        })))
    }

    fn is_own_camouflage(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.has(dict_id, u.get(this, "ownCamouflages")?)))
    }

    fn has_camouflage_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = Flag(u.compare(
                Number(f64::from(u.int(u.get(item, "camoAvailable")?))),
                Number(0.0),
                Comparison::Greater,
            ));
            if u.truth(test) {
                test
            } else {
                Flag(u.has(
                    Number(f64::from(u.int(u.get(item, "dictId")?))),
                    u.get(this, "skinHosts")?,
                ))
            }
        })))
    }

    fn camouflage_goes_on(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let camouflage_dict_id = Number(f64::from(u.int(Value::arg(args, 1))));

        let hosts = u.cast(
            u.at(u.get(this, "ownCamouflages")?, camouflage_dict_id)?,
            u.class("Array")?,
        );
        Ok(Flag(u.truth(if u.truth(hosts) {
            Flag(!u.equals(
                u.send(
                    hosts,
                    "indexOf",
                    &[Number(f64::from(u.int(u.get(item, "dictId")?)))],
                )?,
                Number(-1.0),
            ))
        } else {
            Flag(u.compare(
                Number(f64::from(u.int(u.get(item, "camoAvailable")?))),
                Number(0.0),
                Comparison::Greater,
            ))
        })))
    }

    fn is_weapon_category(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let category = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = {
                        let test = {
                            let test = Flag(u.equals(category, Number(8.0)));
                            if u.truth(test) {
                                test
                            } else {
                                Flag(u.equals(category, Number(13.0)))
                            }
                        };
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(category, Number(14.0)))
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(category, Number(15.0)))
                    }
                };
                if u.truth(test) {
                    test
                } else {
                    Flag(u.equals(category, Number(16.0)))
                }
            };
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(category, Number(17.0)))
            }
        })))
    }

    fn attachment_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut row: Value;

        let part_slot = Number(f64::from(u.int(u.send(
            u.class("survarium.item.WeaponParts")?,
            "slotOf",
            &[dict_id],
        )?)));
        if u.compare(
            part_slot,
            u.get(this, "PART_FIRST")?,
            Comparison::GreaterEqual,
        ) {
            return Ok(Number(f64::from(u.int(part_slot))));
        }
        if (u.compare(dict_id, Number(2101.0), Comparison::GreaterEqual))
            && (u.compare(dict_id, Number(2199.0), Comparison::LessEqual))
        {
            return Ok(Number(f64::from(u.int(Number(3.0)))));
        }
        if !(u.truth(u.get(this, "_moduleSlots")?)) {
            u.set(
                this,
                "_moduleSlots",
                u.construct(u.class("Dictionary")?, &[])?,
            )?;
            {
                let iteration_values = u.get(u.class("survarium.data.ModuleKinds")?, "muzzle")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    u.put(
                        u.get(this, "_moduleSlots")?,
                        u.get(row, "dict")?,
                        Number(4.0),
                    )?;
                }
            }
            {
                let iteration_values = u.get(u.class("survarium.data.ModuleKinds")?, "grip")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    u.put(
                        u.get(this, "_moduleSlots")?,
                        u.get(row, "dict")?,
                        Number(5.0),
                    )?;
                }
            }
        }
        Ok(Number(f64::from(u.int(
            if u.has(dict_id, u.get(this, "_moduleSlots")?) {
                Number(f64::from(
                    u.int(u.at(u.get(this, "_moduleSlots")?, dict_id)?),
                ))
            } else {
                Number(-1.0)
            },
        ))))
    }

    fn filter_category(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let slot = Number(f64::from(u.int(
            if u.equals(
                Number(f64::from(u.int(u.get(item, "category")?))),
                Number(22.0),
            ) {
                u.send(
                    this,
                    "attachmentSlot",
                    &[Number(f64::from(u.int(u.get(item, "dictId")?)))],
                )?
            } else {
                Number(-1.0)
            },
        )));
        if u.compare(slot, u.get(this, "PART_FIRST")?, Comparison::GreaterEqual) {
            return Ok(Number(f64::from(u.int(Number(103.0)))));
        }
        Ok(Number(f64::from(u.int(if u.equals(slot, Number(4.0)) {
            Number(101.0)
        } else {
            if u.equals(slot, Number(5.0)) {
                Number(102.0)
            } else {
                Number(f64::from(u.int(u.get(item, "category")?)))
            }
        }))))
    }

    fn has_attachments(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth({
            let test = Flag(u.truth(u.at(u.get(this, "attachmentPairs")?, weapon_dict_id)?));
            if u.truth(test) {
                test
            } else {
                u.send(this, "takesSecondSight", &[weapon_dict_id])?
            }
        })))
    }

    fn second_sights_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut row: Value;

        if !(u.truth(u.get(this, "_secondSights")?)) {
            u.set(
                this,
                "_secondSights",
                u.construct(u.class("Dictionary")?, &[])?,
            )?;
            {
                let iteration_values = u.get(u.class("survarium.data.SecondSights")?, "fits")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    if !(u.truth(u.at(u.get(this, "_secondSights")?, u.get(row, "weapon")?)?)) {
                        u.put(
                            u.get(this, "_secondSights")?,
                            u.get(row, "weapon")?,
                            u.record(&[]),
                        )?;
                    }
                    u.put(
                        u.at(u.get(this, "_secondSights")?, u.get(row, "weapon")?)?,
                        u.get(row, "optic")?,
                        Number(f64::from(u.int(u.get(row, "sides")?))),
                    )?;
                }
            }
        }
        u.at(u.get(this, "_secondSights")?, weapon_dict_id)
    }

    fn second_sight_sides(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let optic_dict_id = Number(f64::from(u.int(Value::arg(args, 1))));

        let optics = u.send(this, "secondSightsOf", &[weapon_dict_id])?;
        Ok(Number(f64::from(u.int(
            if (u.truth(optics)) && (u.has(optic_dict_id, optics)) {
                Number(f64::from(u.int(u.at(optics, optic_dict_id)?)))
            } else {
                Number(0.0)
            },
        ))))
    }

    fn takes_second_sight(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Flag(u.truth(u.send(
            this,
            "secondSightsOf",
            &[weapon_dict_id],
        )?)))
    }

    fn slot_takes(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let slot = Number(f64::from(u.int(Value::arg(args, 1))));
        let attachment_dict_id = Number(f64::from(u.int(Value::arg(args, 2))));
        if u.equals(slot, Number(6.0)) {
            return Ok(Flag(!u.equals(
                u.send(
                    this,
                    "secondSightSides",
                    &[weapon_dict_id, attachment_dict_id],
                )?,
                Number(0.0),
            )));
        }
        Ok(Flag(u.truth({
            let test = u.send(this, "pairFits", &[weapon_dict_id, attachment_dict_id])?;
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.send(this, "attachmentSlot", &[attachment_dict_id])?, slot))
            }
        })))
    }

    fn takes_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let slot = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut attachment: Value;

        if u.equals(slot, Number(6.0)) {
            return Ok(Flag(u.truth(u.send(
                this,
                "takesSecondSight",
                &[weapon_dict_id],
            )?)));
        }
        {
            let iteration_values = u.cast(
                u.at(u.get(this, "attachmentPairs")?, weapon_dict_id)?,
                u.class("Array")?,
            );
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                attachment = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                if u.equals(u.send(this, "attachmentSlot", &[attachment])?, slot) {
                    return Ok(Flag(true));
                }
            }
        }
        Ok(Flag(false))
    }

    fn is_upgradeable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let category = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(item, "category")?)))),
        ));
        if u.truth(u.send(this, "isWeaponCategory", &[category])?) {
            return Ok(Flag(u.truth({
                let test = u.send(
                    this,
                    "hasAttachments",
                    &[Number(f64::from(u.int(u.get(item, "dictId")?)))],
                )?;
                if u.truth(test) {
                    test
                } else {
                    u.send(this, "hasAppearance", &[item])?
                }
            })));
        }
        Ok(Flag(u.truth({
            let test = {
                let test = Flag(u.compare(category, Number(1.0), Comparison::GreaterEqual));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(category, Number(7.0), Comparison::LessEqual))
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.send(this, "hasAppearance", &[item])?
            }
        })))
    }

    fn has_appearance(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = u.send(this, "hasCamouflageSlot", &[item])?;
            if u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    Number(f64::from(u.int(u.get(item, "decalAvailable")?))),
                    Number(0.0),
                    Comparison::Greater,
                ))
            }
        })))
    }

    fn lists_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if ((!(u.truth(u.get(this, "instance")?)))
            || (!(u.truth(u.path(this, &["instance", "visible"])?))))
            || (!(u.truth(u.path(this, &["instance", "_data"])?)))
        {
            return Ok(Flag(true));
        }
        if u.equals(
            Number(f64::from(u.int(u.get(item, "category")?))),
            Number(25.0),
        ) {
            return Ok(Flag(u.truth(u.send(
                this,
                "camouflageGoesOn",
                &[
                    u.path(this, &["instance", "_data"])?,
                    Number(f64::from(u.int(u.get(item, "dictId")?))),
                ],
            )?)));
        }
        Ok(Flag(u.truth({
            let test = Flag(
                !(u.truth({
                    let test = Flag(u.compare(
                        u.get(this, "hostDictId")?,
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(
                            Number(f64::from(u.int(u.get(item, "category")?))),
                            Number(22.0),
                        ))
                    }
                })),
            );
            if u.truth(test) {
                test
            } else {
                u.send(
                    this,
                    "fits",
                    &[
                        u.get(this, "hostDictId")?,
                        Number(f64::from(u.int(u.get(item, "dictId")?))),
                    ],
                )?
            }
        })))
    }

    fn offers_to_buy(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = {
                        let test = {
                            let test = {
                                let test = Flag(u.truth(u.get(this, "instance")?));
                                if !u.truth(test) {
                                    test
                                } else {
                                    u.path(this, &["instance", "visible"])?
                                }
                            };
                            if !u.truth(test) {
                                test
                            } else {
                                Flag(u.compare(
                                    u.get(this, "hostDictId")?,
                                    Number(0.0),
                                    Comparison::GreaterEqual,
                                ))
                            }
                        };
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.truth(item))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(
                            Number(f64::from(u.int(u.get(item, "descriptor")?))),
                            Number(200.0),
                        ))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(
                        Number(f64::from(u.int(u.get(item, "category")?))),
                        Number(22.0),
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.send(
                    this,
                    "fits",
                    &[
                        u.get(this, "hostDictId")?,
                        Number(f64::from(u.int(u.get(item, "dictId")?))),
                    ],
                )?
            }
        })))
    }

    fn fits(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let attachment_dict_id = Number(f64::from(u.int(Value::arg(args, 1))));
        Ok(Flag(u.truth({
            let test = u.send(this, "pairFits", &[weapon_dict_id, attachment_dict_id])?;
            if u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.send(
                        this,
                        "secondSightSides",
                        &[weapon_dict_id, attachment_dict_id],
                    )?,
                    Number(0.0),
                ))
            }
        })))
    }

    fn pair_fits(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let attachment_dict_id = Number(f64::from(u.int(Value::arg(args, 1))));

        let attachments = u.cast(
            u.at(u.get(this, "attachmentPairs")?, weapon_dict_id)?,
            u.class("Array")?,
        );
        Ok(Flag(u.truth({
            let test = Flag(u.truth(attachments));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.send(attachments, "indexOf", &[attachment_dict_id])?,
                    Number(-1.0),
                ))
            }
        })))
    }

    fn weapons_for(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let attachment_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut weapon_key: Value;
        let mut row: Value;

        let mut weapons = u.construct(u.class("Array")?, &[])?;
        if u.has(attachment_dict_id, u.get(this, "ownCamouflages")?) {
            weapons = u.send(
                u.cast(
                    u.at(u.get(this, "ownCamouflages")?, attachment_dict_id)?,
                    u.class("Array")?,
                ),
                "concat",
                &[],
            )?;
            u.send(weapons, "sort", &[u.get(u.class("Array")?, "NUMERIC")?])?;
            return Ok(weapons);
        }
        {
            let iteration_values = u.get(this, "attachmentPairs")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                weapon_key = u.coerce(key_of, Kind::String);
                if !u.equals(
                    u.send(
                        u.cast(
                            u.at(u.get(this, "attachmentPairs")?, weapon_key)?,
                            u.class("Array")?,
                        ),
                        "indexOf",
                        &[attachment_dict_id],
                    )?,
                    Number(-1.0),
                ) {
                    u.send(weapons, "push", &[Number(f64::from(u.int(weapon_key)))])?;
                }
            }
        }
        {
            let iteration_values = u.get(u.class("survarium.data.SecondSights")?, "fits")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                row = u.at(iteration_values, key_of)?;
                if (u.equals(
                    Number(f64::from(u.int(u.get(row, "optic")?))),
                    attachment_dict_id,
                )) && (u.equals(
                    u.send(
                        weapons,
                        "indexOf",
                        &[Number(f64::from(u.int(u.get(row, "weapon")?)))],
                    )?,
                    Number(-1.0),
                )) {
                    u.send(
                        weapons,
                        "push",
                        &[Number(f64::from(u.int(u.get(row, "weapon")?)))],
                    )?;
                }
            }
        }
        u.send(weapons, "sort", &[u.get(u.class("Array")?, "NUMERIC")?])?;
        Ok(weapons)
    }

    fn greyed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if (((!(u.truth(u.get(this, "instance")?)))
            || (!(u.truth(u.path(this, &["instance", "visible"])?))))
            || (u.compare(u.get(this, "hostDictId")?, Number(0.0), Comparison::Less)))
            || (!(u.truth(item)))
        {
            return Ok(Flag(false));
        }
        if u.equals(u.get(item, "category")?, Number(25.0)) {
            return Ok(Flag(
                !u.send(u.get(this, "instance")?, "blockedWhy", &[item])?
                    .missing(),
            ));
        }
        if !u.equals(u.get(item, "category")?, Number(22.0)) {
            return Ok(Flag(false));
        }
        if u.truth(u.path(this, &["instance", "_chosenSlot"])?) {
            return Ok(Flag(u.truth({
                let test = Flag(
                    !(u.truth(u.send(
                        this,
                        "slotTakes",
                        &[
                            u.get(this, "hostDictId")?,
                            u.path(this, &["instance", "_chosenSlot", "index"])?,
                            Number(f64::from(u.int(u.get(item, "dictId")?))),
                        ],
                    )?)),
                );
                if u.truth(test) {
                    test
                } else {
                    Flag(
                        !u.send(
                            u.get(this, "instance")?,
                            "inTheWay",
                            &[
                                u.path(this, &["instance", "_chosenSlot", "index"])?,
                                Number(f64::from(u.int(u.get(item, "dictId")?))),
                            ],
                        )?
                        .missing(),
                    )
                }
            })));
        }
        Ok(Flag(u.truth({
            let test = Flag(
                !(u.truth(u.send(
                    this,
                    "fits",
                    &[
                        u.get(this, "hostDictId")?,
                        Number(f64::from(u.int(u.get(item, "dictId")?))),
                    ],
                )?)),
            );
            if u.truth(test) {
                test
            } else {
                Flag(
                    !u.send(u.get(this, "instance")?, "blockedWhy", &[item])?
                        .missing(),
                )
            }
        })))
    }

    fn attach(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        if ((((!(u.truth(u.get(this, "instance")?)))
            || (!(u.truth(u.path(this, &["instance", "visible"])?))))
            || (!(u.truth(u.path(this, &["instance", "_data"])?))))
            || (!(u.truth(item))))
            || (u.truth(u.path(this, &["instance", "decalControl", "visible"])?))
        {
            return Ok(Flag(false));
        }
        if !u.path(this, &["instance", "_sandbox"])?.missing() {
            return Ok(Flag(u.truth(u.send(
                u.get(this, "instance")?,
                "sandboxPick",
                &[item],
            )?)));
        }
        let slot = u.send(u.get(this, "instance")?, "slotFor", &[item])?;
        if slot.missing() {
            return Ok(Flag(false));
        }
        u.send(
            u.get(this, "instance")?,
            "put",
            &[
                slot,
                Number(f64::from(u.int(u.get(item, "itemId")?) as u32)),
            ],
        )?;
        Ok(Flag(true))
    }

    fn open_weapon(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(
            if (((((u.truth(u.get(this, "instance")?))
                && (u.truth(u.path(this, &["instance", "visible"])?)))
                && (u.compare(
                    u.get(this, "hostDictId")?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                )))
                && (u.truth(u.path(this, &["instance", "_data"])?)))
                && (!(u.truth(u.path(this, &["instance", "decalControl", "visible"])?))))
                && (u.path(this, &["instance", "_sandbox"])?.missing())
            {
                Number(f64::from(
                    u.int(u.path(this, &["instance", "_data", "itemId"])?) as u32,
                ))
            } else {
                Number(0.0)
            },
        ) as u32)))
    }

    fn near_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let slot = if (!u.equals(u.send(this, "openWeapon", &[])?, Number(0.0))) && (u.truth(item))
        {
            u.send(u.get(this, "instance")?, "slotFor", &[item])?
        } else {
            Null
        };
        Ok(Number(f64::from(u.int(if u.truth(slot) {
            Number(f64::from(u.int(u.get(slot, "index")?)))
        } else {
            Number(-1.0)
        }))))
    }

    fn buy_attachment(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        if ((!(u.truth(u.send(this, "offersToBuy", &[item])?)))
            || (!(u.truth(u.path(this, &["instance", "_data"])?))))
            || (u.truth(u.path(this, &["instance", "decalControl", "visible"])?))
        {
            return Ok(Flag(false));
        }
        if !u.path(this, &["instance", "_sandbox"])?.missing() {
            return Ok(Flag(u.truth(u.send(
                u.get(this, "instance")?,
                "sandboxPick",
                &[item],
            )?)));
        }
        let slot = u.send(u.get(this, "instance")?, "slotFor", &[item])?;
        if slot.missing() {
            return Ok(Flag(false));
        }
        u.send(u.get(this, "instance")?, "buyInto", &[slot, item])?;
        Ok(Flag(true))
    }

    fn kit_upgrades(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let upgrades = Value::arg(args, 0);
        let second_item = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))) as u32,
        ));

        let mut upgrade: Value;
        let mut named: Value;
        let mut k: Value;
        let mut item: Value;
        let mut used: Value;

        let out = u.list(&[]);
        let mut i = Number(0.0);

        if !(u.truth(upgrades)) {
            return Ok(out);
        }

        while u.compare(i, u.get(upgrades, "length")?, Comparison::Less) {
            u.iteration()?;
            upgrade = u.at(upgrades, i)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            if (!(u.truth(upgrade))) || (u.get(upgrade, "kit_own")?.missing()) {
                u.send(out, "push", &[upgrade])?;
                continue;
            }
            used = u.list(&[]);
            if !u.equals(
                Number(f64::from(u.int(u.get(upgrade, "id")?) as u32)),
                Number(0.0),
            ) {
                u.send(
                    out,
                    "push",
                    &[u.send(
                        this,
                        "kitEntry",
                        &[
                            Number(f64::from(u.int(u.get(upgrade, "id")?) as u32)),
                            Number(f64::from(u.int(u.get(upgrade, "kit_own")?))),
                            upgrade,
                        ],
                    )?],
                )?;
                u.send(
                    used,
                    "push",
                    &[Number(f64::from(u.int(u.get(upgrade, "id")?) as u32))],
                )?;
            }
            named = u.list(&[
                u.list(&[
                    Number(2.0),
                    Number(f64::from(u.int(u.get(upgrade, "kit_camo")?))),
                ]),
                u.list(&[
                    Number(4.0),
                    Number(f64::from(u.int(u.get(upgrade, "kit_muzzle")?))),
                ]),
                u.list(&[
                    Number(5.0),
                    Number(f64::from(u.int(u.get(upgrade, "kit_grip")?))),
                ]),
                u.list(&[
                    Number(6.0),
                    Number(f64::from(u.int(u.get(upgrade, "kit_second")?))),
                ]),
            ]);
            k = Number(0.0);

            while u.compare(k, u.get(named, "length")?, Comparison::Less) {
                u.iteration()?;
                if ((u.equals(u.at(u.at(named, k)?, Number(0.0))?, Number(6.0)))
                    && (u.truth(u.at(u.at(named, k)?, Number(1.0))?)))
                    && (u.truth(second_item))
                {
                    item = u.send(this, "inventoryItem", &[second_item])?;
                    if (u.truth(item))
                        && ((!u
                            .equals(u.get(item, "dictId")?, u.at(u.at(named, k)?, Number(1.0))?))
                            || (u.compare(
                                u.send(used, "indexOf", &[second_item])?,
                                Number(0.0),
                                Comparison::GreaterEqual,
                            )))
                    {
                        item = Null;
                    }
                } else {
                    item = if !u.equals(u.at(u.at(named, k)?, Number(1.0))?, Number(0.0)) {
                        u.send(
                            this,
                            "inventoryItemOf",
                            &[u.at(u.at(named, k)?, Number(1.0))?, used],
                        )?
                    } else {
                        Null
                    };
                }
                if u.truth(item) {
                    u.send(
                        out,
                        "push",
                        &[u.send(
                            this,
                            "kitEntry",
                            &[
                                Number(f64::from(u.int(u.get(item, "itemId")?) as u32)),
                                u.at(u.at(named, k)?, Number(0.0))?,
                                upgrade,
                            ],
                        )?],
                    )?;
                    u.send(
                        used,
                        "push",
                        &[Number(f64::from(u.int(u.get(item, "itemId")?) as u32))],
                    )?;
                }
                k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
            }
        }
        Ok(out)
    }

    fn kit_entry(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let slot = Number(f64::from(u.int(Value::arg(args, 1))));
        let kit = Value::arg(args, 2);

        let entry = u.record(&[("id", item_id), ("param", slot)]);
        if u.equals(slot, Number(6.0)) {
            u.set(
                entry,
                "side",
                u.send(
                    u.class("survarium.upgrade.SightPlace")?,
                    "sideOf",
                    &[Number(f64::from(u.int(u.get(kit, "kit_side")?) as u32))],
                )?,
            )?;
        }
        Ok(entry)
    }

    fn inventory_item_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let except = args.get(1).copied().unwrap_or(Null);
        if (!(u.truth(u.get(this, "instance")?)))
            || (!(u.truth(u.path(this, &["instance", "_inventory"])?)))
        {
            return Ok(Null);
        }
        u.send(
            u.path(this, &["instance", "_inventory"])?,
            "getInventoryItemOf",
            &[dict_id, except],
        )
    }

    fn inventory_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if (!(u.truth(u.get(this, "instance")?)))
            || (!(u.truth(u.path(this, &["instance", "_inventory"])?)))
        {
            return Ok(Null);
        }
        u.send(
            u.path(this, &["instance", "_inventory"])?,
            "getInventoryItem",
            &[item_id],
        )
    }

    fn kit_weapons(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(
            if (u.truth(u.get(this, "instance")?))
                && (u.truth(u.path(this, &["instance", "_inventory"])?))
            {
                u.send(
                    u.path(this, &["instance", "_inventory"])?,
                    "kitWeaponDicts",
                    &[],
                )?
            } else {
                u.list(&[])
            },
        )
    }

    fn wearers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        if (!(u.truth(item))) || (!(u.truth(u.get(item, "slotTarget")?))) {
            return Ok(Null);
        }
        let wearer = u.send(
            this,
            "inventoryItem",
            &[Number(f64::from(u.int(u.get(item, "slotTarget")?) as u32))],
        )?;
        Ok(if u.truth(wearer) {
            u.list(&[u.get(wearer, "name")?])
        } else {
            Null
        })
    }

    fn attached_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let slot = Number(f64::from(u.int(Value::arg(args, 1))));
        let mut upgrade: Value;

        if (!(u.truth(item))) || (!(u.truth(u.cast(u.get(item, "upgrades")?, u.class("Array")?)))) {
            return Ok(Null);
        }
        {
            let iteration_values = u.send(this, "fitted", &[item])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                upgrade = u.at(iteration_values, key_of)?;
                if (u.truth(upgrade))
                    && (u.equals(Number(f64::from(u.int(u.get(upgrade, "param")?))), slot))
                {
                    return u.send(
                        this,
                        "inventoryItem",
                        &[Number(f64::from(u.int(u.get(upgrade, "id")?) as u32))],
                    );
                }
            }
        }
        Ok(Null)
    }

    fn second_sight_side(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let mut upgrade: Value;

        if (!(u.truth(item))) || (!(u.truth(u.cast(u.get(item, "upgrades")?, u.class("Array")?)))) {
            return Ok(Number(0.0));
        }
        {
            let iteration_values = u.send(this, "fitted", &[item])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                upgrade = u.at(iteration_values, key_of)?;
                if (u.truth(upgrade))
                    && (u.equals(
                        Number(f64::from(u.int(u.get(upgrade, "param")?))),
                        Number(6.0),
                    ))
                {
                    return Ok(Number(f64::from(
                        u.int(Number(f64::from(u.int(u.get(upgrade, "side")?)))),
                    )));
                }
            }
        }
        Ok(Number(0.0))
    }

    fn attachment_stats(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut row: Value;

        if !(u.truth(u.get(this, "_stats")?)) {
            u.set(this, "_stats", u.construct(u.class("Dictionary")?, &[])?)?;
            u.put(
                u.get(this, "_stats")?,
                u.get(this, "PAIRED_MAG")?,
                u.get(u.class("survarium.data.PairedReload")?, "times")?,
            )?;
            {
                let iteration_values =
                    u.get(u.class("survarium.data.AttachmentStats")?, "stats")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    row = u.at(iteration_values, key_of)?;
                    if !(u.truth(u.at(u.get(this, "_stats")?, u.get(row, "dict")?)?)) {
                        u.put(u.get(this, "_stats")?, u.get(row, "dict")?, u.list(&[]))?;
                    }
                    u.send(
                        u.at(u.get(this, "_stats")?, u.get(row, "dict")?)?,
                        "push",
                        &[row],
                    )?;
                }
            }
        }
        if u.is(u.at(u.get(this, "_stats")?, dict_id)?, u.class("Array")?) {
            return Ok(u.cast(u.at(u.get(this, "_stats")?, dict_id)?, u.class("Array")?));
        }
        u.send(
            u.class("survarium.item.WeaponParts")?,
            "magazineStats",
            &[
                dict_id,
                if (u.truth(u.get(this, "instance")?))
                    && (u.truth(u.path(this, &["instance", "visible"])?))
                {
                    u.get(this, "hostDictId")?
                } else {
                    Number(-1.0)
                },
            ],
        )
    }

    fn with_fitted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let mut module: Value;
        let mut row: Value;
        let mut slot: Value;
        let all = if u.is(u.get(item, "modifiers")?, u.class("Array")?) {
            u.send(
                u.cast(u.get(item, "modifiers")?, u.class("Array")?),
                "concat",
                &[],
            )?
        } else {
            u.list(&[])
        };

        {
            let iteration_values = u.list(&[Number(4.0), Number(5.0)]);
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = Number(f64::from(u.int(u.at(iteration_values, key_of)?)));
                module = u.send(this, "attachedIn", &[item, slot])?;
                if !(u.truth(module)) {
                    continue;
                }
                {
                    let iteration_values = u.send(
                        this,
                        "attachmentStats",
                        &[Number(f64::from(u.int(u.get(module, "dictId")?)))],
                    )?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        row = u.at(iteration_values, key_of)?;
                        if u.compare(u.get(row, "prop")?, Number(0.0), Comparison::Greater) {
                            u.send(
                                all,
                                "push",
                                &[u.record(&[(
                                    "props",
                                    u.list(&[u.record(&[
                                        ("prop_id", u.get(row, "prop")?),
                                        ("prop_value", u.get(row, "share")?),
                                    ])]),
                                )])],
                            )?;
                        }
                    }
                }
            }
        }
        Ok(all)
    }

    fn attached_scope(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let scope_ = u.send(this, "attachedIn", &[item, Number(3.0)])?;
        Ok(
            if (u.truth(scope_)) && (u.equals(u.get(scope_, "category")?, Number(22.0))) {
                scope_
            } else {
                Null
            },
        )
    }

    fn fit_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        let new_text = u.coerce(Value::arg(args, 1), Kind::String);
        let max_width = Number(u.number(Value::arg(args, 2)));

        let format = u.get(field, "defaultTextFormat")?;
        if !(u.has(field, u.get(this, "textSizes")?)) {
            u.put(
                u.get(this, "textSizes")?,
                field,
                Number(f64::from(u.int(u.get(format, "size")?))),
            )?;
        }
        let mut font_size = Number(f64::from(u.int(Number(f64::from(
            u.int(u.at(u.get(this, "textSizes")?, field)?),
        )))));
        u.set(format, "size", font_size)?;
        u.set(field, "defaultTextFormat", format)?;
        u.set(field, "text", new_text)?;

        while ((u.compare(u.get(field, "textWidth")?, max_width, Comparison::Greater))
            || (u.compare(u.get(field, "numLines")?, Number(1.0), Comparison::Greater)))
            && (u.compare(font_size, Number(9.0), Comparison::Greater))
        {
            u.iteration()?;
            font_size = Number(f64::from(u.int(Number((u.number(font_size)) - 1.0))));
            u.set(format, "size", font_size)?;
            u.set(field, "defaultTextFormat", format)?;
            u.set(field, "text", new_text)?;
        }
        Ok(Undefined)
    }

    fn get_pair(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let first_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let second_dict_id = Number(f64::from(u.int(Value::arg(args, 1))));
        if (u.truth(u.cast(
            u.at(u.get(this, "_itemsAgreements")?, first_dict_id)?,
            u.class("Array")?,
        ))) && (!u.equals(
            u.send(
                u.cast(
                    u.at(u.get(this, "_itemsAgreements")?, first_dict_id)?,
                    u.class("Array")?,
                ),
                "indexOf",
                &[second_dict_id],
            )?,
            Number(-1.0),
        )) {
            return Ok(Flag(true));
        }
        if (u.truth(u.cast(
            u.at(u.get(this, "_itemsAgreements")?, second_dict_id)?,
            u.class("Array")?,
        ))) && (!u.equals(
            u.send(
                u.cast(
                    u.at(u.get(this, "_itemsAgreements")?, second_dict_id)?,
                    u.class("Array")?,
                ),
                "indexOf",
                &[first_dict_id],
            )?,
            Number(-1.0),
        )) {
            return Ok(Flag(true));
        }
        Ok(Flag(false))
    }

    fn set_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "x",
            Number(
                (f64::from(u.int(Number(
                    (u.number(value)) * (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
                )))) / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "y",
            Number(
                (f64::from(u.int(Number(
                    (u.number(value)) * (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
                )))) / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_inventory(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let inventory = Value::arg(args, 0);
        let bar_class: Value;
        u.set(this, "_inventory", inventory)?;
        if !(u.truth(u.get(this, "_scroll")?)) {
            bar_class = u.cast(
                u.path(inventory, &["scrollBar", "constructor"])?,
                u.class("Class")?,
            );
            u.set(this, "_scroll", u.construct(bar_class, &[])?)?;
            u.set(u.get(this, "_scroll")?, "name", u.text("attachmentScroll"))?;
            u.set(u.get(this, "_scroll")?, "visible", Flag(false))?;
            u.set(u.get(this, "_scroll")?, "tabEnabled", Flag(false))?;
            u.set(
                u.get(this, "_scroll")?,
                "trackMode",
                u.path(inventory, &["scrollBar", "trackMode"])?,
            )?;
            u.set(
                u.get(this, "_scroll")?,
                "minThumbSize",
                u.path(inventory, &["scrollBar", "minThumbSize"])?,
            )?;
            u.send(
                u.get(this, "_scroll")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "SCROLL")?,
                    u.get(this, "onAttachmentScroll")?,
                ],
            )?;
            u.send(
                u.get(this, "container")?,
                "addChild",
                &[u.get(this, "_scroll")?],
            )?;
            u.send(
                u.get(this, "container")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_WHEEL")?,
                    u.get(this, "wheelAttachments")?,
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "_scroll")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "interruptScroll")?,
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "_scroll")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "COMPLETE")?,
                    u.get(this, "snapScroll")?,
                ],
            )?;
        }
        u.set(
            this,
            "btnCancel",
            u.path(this, &["container", "btnCancel"])?,
        )?;
        u.set(this, "btnAccept", u.get(this, "btnCancel")?)?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "acceptChanges")?],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "btnAccept")?, u.text("confirm")],
        )?;
        Ok(Undefined)
    }

    fn on_drag(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (event.missing()) || (u.get(event, "dragData")?.missing()) {
            return Ok(Undefined);
        }
        if u.equals(u.get(event, "type")?, u.text("dragStart")) {
            u.send(
                this,
                "selectAgeements",
                &[
                    u.path(event, &["dragData", "category"])?,
                    u.path(event, &["dragData", "dictId"])?,
                ],
            )?;
        } else {
            u.send(this, "deselectAgeements", &[])?;
        }
        Ok(Undefined)
    }

    fn exit_decal_edit(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "lockControls", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn set_item_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_item_id(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(if u.truth(u.get(this, "_data")?) {
            u.path(this, &["_data", "itemId"])?
        } else {
            Number(0.0)
        }) as u32)))
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_data = Value::arg(args, 0);
        let reset_slots = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        let page = Number(f64::from(
            u.int(args.get(2).copied().unwrap_or(Number(-1.0))),
        ));
        u.send(this, "finishScroll", &[])?;
        u.set(u.get(this, "_rowLayer")?, "mask", Null)?;
        u.send(u.path(this, &["_rowMask", "graphics"])?, "clear", &[])?;
        u.set(u.get(this, "_scroll")?, "visible", Flag(false))?;
        if u.truth(reset_slots) {
            u.set(u.get(this, "_scroll")?, "position", Number(0.0))?;
        }
        u.set(this, "_data", item_data)?;
        u.set(this, "_openOn", page)?;
        if u.truth(reset_slots) {
            u.set(this, "_rangeItem", Number(0.0))?;
        }
        u.set(this, "_hasChanges", Flag(false))?;
        u.set(
            u.get(this, "container")?,
            "x",
            Number(
                ((u.number(u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "columnRight",
                    &[u.get(this, "_inventory")?],
                )?)) - (u.number(u.get(this, "x")?)))
                    - (184.0),
            ),
        )?;
        u.set(
            u.get(this, "container")?,
            "y",
            Number(
                (u.number(u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "columnTop",
                    &[u.get(this, "_inventory")?],
                )?)) - (u.number(u.get(this, "y")?)),
            ),
        )?;
        u.set(
            u.get(this, "decalControl")?,
            "x",
            Number(
                (u.number(u.plus(
                    Number(
                        ((u.number(u.get(u.class("MainScene")?, "stageWidth")?))
                            - (u.number(u.path(this, &["decalControl", "width"])?)))
                            - (u.number(u.path(this, &["container", "x"])?)),
                    ),
                    Number(320.0),
                ))) / (2.0),
            ),
        )?;
        u.set(u.get(this, "decalControl")?, "y", Number(160.0))?;
        u.set(
            u.get(this, "infoContainer")?,
            "x",
            Number(
                (u.number(u.plus(
                    Number(
                        ((u.number(u.get(u.class("MainScene")?, "stageWidth")?))
                            - (u.number(u.path(this, &["infoContainer", "width"])?)))
                            - (u.number(u.path(this, &["container", "x"])?)),
                    ),
                    Number(320.0),
                ))) / (2.0),
            ),
        )?;
        u.set(
            u.get(this, "infoContainer")?,
            "y",
            Number(
                ((u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                    - (u.number(u.path(this, &["infoContainer", "height"])?)))
                    - (100.0),
            ),
        )?;
        u.set(u.get(this, "previewHint")?, "visible", Flag(false))?;
        u.set(u.get(this, "infoContainer")?, "visible", Flag(true))?;
        u.set(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "hostDictId",
            if (u.truth(item_data))
                && (u.truth(u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "isWeaponCategory",
                    &[Number(f64::from(u.int(u.get(item_data, "category")?)))],
                )?))
            {
                Number(f64::from(u.int(u.get(item_data, "dictId")?)))
            } else {
                Number(-1.0)
            },
        )?;
        u.send(this, "updateData", &[reset_slots])?;
        if u.get(this, "_sandbox")?.missing() {
            u.send(this, "previewReticles", &[])?;
        }
        Ok(Undefined)
    }

    fn preview_reticles(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.compare(
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
            Number(0.0),
            Comparison::Less,
        )) || (!(u.truth(u.get(this, "_data")?)))
        {
            return Ok(Undefined);
        }
        let main = u.cast(
            u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "attachedScope",
                &[u.get(this, "_data")?],
            )?,
            u.class("survarium.data.ItemData")?,
        );
        let second = u.cast(
            u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "attachedIn",
                &[u.get(this, "_data")?, Number(6.0)],
            )?,
            u.class("survarium.data.ItemData")?,
        );
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("srp_bench_reticles"),
                Number(f64::from(
                    u.int(u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?) as u32,
                )),
                Number(f64::from(
                    u.int(if (u.truth(main)) && (u.truth(u.get(main, "reticle")?)) {
                        u.get(main, "itemId")?
                    } else {
                        Number(0.0)
                    }) as u32,
                )),
                Number(f64::from(u.int(
                    if (u.truth(second)) && (u.truth(u.get(second, "reticle")?)) {
                        u.get(second, "itemId")?
                    } else {
                        Number(0.0)
                    },
                ) as u32)),
            ],
        )?;
        Ok(Undefined)
    }

    fn update_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let reset_slots = Flag(u.truth(args.first().copied().unwrap_or(Flag(true))));
        let upgrade_count: Value;
        let mut i: Value;
        let mut slot_count: Value;
        let mut j: Value;
        let mut slot: Value;
        let mut slot_data: Value;
        let upgrades: Value;
        let single_decal: Value;

        if u.truth(u.get(this, "_data")?) {
            u.set(
                u.get(this, "decalSlot")?,
                "visible",
                Flag(u.compare(
                    u.send(this, "armourDecals", &[])?,
                    Number(0.0),
                    Comparison::Greater,
                )),
            )?;
            u.set(
                u.get(this, "decalSlot1")?,
                "visible",
                Flag(u.compare(
                    u.send(this, "armourDecals", &[])?,
                    Number(1.0),
                    Comparison::Greater,
                )),
            )?;
            u.set(
                u.get(this, "decalSlot2")?,
                "visible",
                Flag(u.compare(
                    u.send(this, "armourDecals", &[])?,
                    Number(2.0),
                    Comparison::Greater,
                )),
            )?;
            u.set(
                u.get(this, "camoSlot")?,
                "visible",
                u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "hasCamouflageSlot",
                    &[u.get(this, "_data")?],
                )?,
            )?;
            u.send(this, "hidePartSlots", &[])?;
            u.set(
                u.get(this, "muzzleSlot")?,
                "visible",
                u.set(
                    u.get(this, "gripSlot")?,
                    "visible",
                    u.set(u.get(this, "secondSightSlot")?, "visible", Flag(false))?,
                )?,
            )?;
            u.send(this, "showPlacement", &[])?;
            if u.truth(reset_slots) {
                u.set(this, "_chosenSlot", Null)?;
                u.set(this, "_buying", u.construct(u.class("Dictionary")?, &[])?)?;
            }
            if u.compare(
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                Number(0.0),
                Comparison::GreaterEqual,
            ) {
                u.set(
                    u.get(this, "decalSlot")?,
                    "visible",
                    Flag(u.compare(
                        u.send(this, "weaponDecals", &[])?,
                        Number(0.0),
                        Comparison::Greater,
                    )),
                )?;
                u.set(
                    u.get(this, "decalSlot1")?,
                    "visible",
                    Flag(u.compare(
                        u.send(this, "weaponDecals", &[])?,
                        Number(1.0),
                        Comparison::Greater,
                    )),
                )?;
                u.set(
                    u.get(this, "decalSlot2")?,
                    "visible",
                    u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "hasCamouflageSlot",
                        &[u.get(this, "_data")?],
                    )?,
                )?;
                u.set(this, "_attachmentSlots", u.list(&[]))?;
                {
                    let iteration_values = u.send(this, "weaponAttachmentSlots", &[])?;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        slot = u.at(iteration_values, key_of)?;
                        u.set(
                            slot,
                            "visible",
                            u.send(
                                u.class("survarium.upgrade.UpgradeWindow")?,
                                "takesSlot",
                                &[
                                    u.get(
                                        u.class("survarium.upgrade.UpgradeWindow")?,
                                        "hostDictId",
                                    )?,
                                    u.get(slot, "index")?,
                                ],
                            )?,
                        )?;
                        if u.truth(u.get(slot, "visible")?) {
                            u.send(u.get(this, "_attachmentSlots")?, "push", &[slot])?;
                        }
                    }
                }
                u.set(this, "_hasAppearance", {
                    let test = Flag(u.get(this, "_sandbox")?.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        {
                            let test = u.path(this, &["decalSlot", "visible"])?;
                            if u.truth(test) {
                                test
                            } else {
                                u.path(this, &["decalSlot2", "visible"])?
                            }
                        }
                    }
                })?;
                if (u.truth(reset_slots))
                    || (!(u.truth(
                        if u.equals(
                            u.get(this, "_page")?,
                            u.get(
                                u.class("survarium.upgrade.UpgradeWindow")?,
                                "PAGE_ATTACHMENTS",
                            )?,
                        ) {
                            Flag(u.compare(
                                u.path(this, &["_attachmentSlots", "length"])?,
                                Number(0.0),
                                Comparison::Greater,
                            ))
                        } else {
                            u.get(this, "_hasAppearance")?
                        },
                    )))
                {
                    u.set(
                        this,
                        "_page",
                        if (!u.get(this, "_sandbox")?.missing())
                            || ((u.compare(
                                u.path(this, &["_attachmentSlots", "length"])?,
                                Number(0.0),
                                Comparison::Greater,
                            )) && (!((u.equals(
                                u.get(this, "_openOn")?,
                                u.get(
                                    u.class("survarium.upgrade.UpgradeWindow")?,
                                    "PAGE_APPEARANCE",
                                )?,
                            )) && (u.truth(u.get(this, "_hasAppearance")?)))))
                        {
                            u.get(
                                u.class("survarium.upgrade.UpgradeWindow")?,
                                "PAGE_ATTACHMENTS",
                            )?
                        } else {
                            u.get(
                                u.class("survarium.upgrade.UpgradeWindow")?,
                                "PAGE_APPEARANCE",
                            )?
                        },
                    )?;
                }
                u.send(this, "placeWeaponSlots", &[])?;
                if !(u.truth(reset_slots)) {
                    u.send(this, "keepHeldAttachments", &[])?;
                }
                u.set(
                    u.get(this, "camoSlot")?,
                    "label",
                    if u.truth(u.at(
                        u.get(u.class("survarium.upgrade.UpgradeWindow")?, "stockScopes")?,
                        u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                    )?) {
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("default_scope")],
                        )?
                    } else {
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("st_srp_scope_slot")],
                        )?
                    },
                )?;
                u.set(
                    u.get(this, "muzzleSlot")?,
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_muzzle_slot")],
                    )?,
                )?;
                u.set(
                    u.get(this, "gripSlot")?,
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_grip_slot")],
                    )?,
                )?;
                u.set(
                    u.get(this, "secondSightSlot")?,
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_second_sight")],
                    )?,
                )?;
                u.send(this, "labelPartSlots", &[])?;
                u.set(
                    u.get(this, "decalSlot2")?,
                    "label",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("camo_slot")],
                    )?,
                )?;
                u.set(
                    u.path(this, &["decalSlot2", "contentCanvas"])?,
                    "scaleX",
                    u.set(
                        u.path(this, &["decalSlot2", "contentCanvas"])?,
                        "scaleY",
                        Number(1.0),
                    )?,
                )?;
            } else {
                u.send(this, "restoreSlots", &[])?;
                single_decal = Flag(u.truth({
                    let test = {
                        let test = Flag(u.equals(
                            Number(f64::from(u.int(u.path(this, &["_data", "category"])?))),
                            Number(1.0),
                        ));
                        if !u.truth(test) {
                            test
                        } else {
                            u.path(this, &["decalSlot", "visible"])?
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!(u.truth(u.path(this, &["camoSlot", "visible"])?)))
                    }
                }));
                if u.truth(single_decal) {
                    u.send(
                        this,
                        "placeSlot",
                        &[
                            u.get(this, "decalSlot")?,
                            u.at(u.get(this, "_slotPlaces")?, u.get(this, "decalSlot1")?)?,
                        ],
                    )?;
                }
                u.send(
                    this,
                    "sizePane",
                    &[if u.truth(single_decal) {
                        Number(
                            (u.number(u.add(&[
                                u.path(this, &["decalSlot", "y"])?,
                                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "LABEL_BOTTOM")?,
                                u.get(
                                    u.class("survarium.upgrade.UpgradeWindow")?,
                                    "ATTACHMENTS_MIN_GAP",
                                )?,
                            ]))) - (u.number(u.get(
                                u.class("survarium.upgrade.UpgradeWindow")?,
                                "ATTACHMENTS_BOTTOM",
                            )?)),
                        )
                    } else {
                        Number(0.0)
                    }],
                )?;
                if u.truth(u.get(this, "_separator")?) {
                    u.set(
                        u.get(this, "_separator")?,
                        "visible",
                        Flag(!(u.truth(single_decal))),
                    )?;
                }
                u.send(this, "configDecalSlot", &[u.get(this, "decalSlot2")?])?;
                u.send(
                    this,
                    "showTitle",
                    &[
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("btn_upgrade_label")],
                        )?,
                        Flag(false),
                    ],
                )?;
                u.send(this, "onLocal", &[Null])?;
                u.set(
                    u.get(this, "infoContainer")?,
                    "y",
                    Number(
                        ((u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                            - (u.number(u.path(this, &["infoContainer", "height"])?)))
                            - (100.0),
                    ),
                )?;
            }
            if (u.truth(reset_slots))
                || ((u.compare(
                    u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                    Number(0.0),
                    Comparison::Less,
                )) && (u.equals(u.path(this, &["_data", "upgrades", "length"])?, Number(0.0))))
            {
                u.send(this, "cleanSlots", &[])?;
            }
            if !u.get(this, "_sandbox")?.missing() {
                u.send(this, "showSandbox", &[])?;
            } else if (u.truth(u.path(this, &["_data", "upgrades"])?)) && (u.truth(reset_slots)) {
                upgrades = if u.compare(
                    u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                ) {
                    u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "fitted",
                        &[u.get(this, "_data")?],
                    )?
                } else {
                    u.path(this, &["_data", "upgrades"])?
                };
                upgrade_count = Number(f64::from(
                    u.int(Number(f64::from(u.int(u.get(upgrades, "length")?)))),
                ));
                i = Number(0.0);

                while u.compare(i, upgrade_count, Comparison::Less) {
                    u.iteration()?;
                    slot_count = Number(f64::from(u.int(Number(f64::from(
                        u.int(u.path(this, &["_slots", "length"])?),
                    )))));
                    j = Number(0.0);

                    while u.compare(j, slot_count, Comparison::Less) {
                        u.iteration()?;
                        slot = u.at(u.get(this, "_slots")?, j)?;
                        if ((u.truth(u.get(slot, "visible")?))
                            && (u.equals(
                                u.get(slot, "index")?,
                                u.get(u.at(upgrades, i)?, "param")?,
                            )))
                            || ((u.equals(u.get(slot, "index")?, Number(3.0)))
                                && (u.get(u.at(upgrades, i)?, "param")?.missing()))
                        {
                            if (!(u.truth(u.get(slot, "data")?)))
                                || (!u.equals(
                                    u.path(slot, &["data", "itemId"])?,
                                    u.get(u.at(upgrades, i)?, "id")?,
                                ))
                            {
                                slot_data = u.send(
                                    this,
                                    "create_item",
                                    &[u.get(u.at(upgrades, i)?, "id")?],
                                )?;
                                u.set(slot, "data", slot_data)?;
                                if u.truth(reset_slots) {
                                    u.set(slot, "startData", slot_data)?;
                                }
                            }
                            if u.equals(slot, u.get(this, "secondSightSlot")?) {
                                u.set(
                                    this,
                                    "_side",
                                    Number(f64::from(u.int(u.get(u.at(upgrades, i)?, "side")?))),
                                )?;
                            }
                            break;
                        }
                        j = Number(f64::from(u.int({
                            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                            j
                        }) as u32));
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
            if u.compare(
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                Number(0.0),
                Comparison::GreaterEqual,
            ) {
                u.send(this, "showPage", &[u.get(this, "_page")?, reset_slots])?;
                u.send(this, "keepNeededParts", &[])?;
            } else if (u.truth(reset_slots)) && (u.truth(u.get(this, "_inventory")?)) {
                u.send(
                    u.get(this, "_inventory")?,
                    "selectCategory",
                    &[
                        u.list(&[Number(25.0), Number(26.0)]),
                        Flag(false),
                        Flag(true),
                    ],
                )?;
            }
        } else {
            u.send(this, "sizePane", &[Number(0.0)])?;
            u.set(
                u.get(this, "decalSlot2")?,
                "visible",
                u.set(
                    u.get(this, "decalSlot1")?,
                    "visible",
                    u.set(
                        u.get(this, "decalSlot")?,
                        "visible",
                        u.set(u.get(this, "camoSlot")?, "visible", Flag(false))?,
                    )?,
                )?,
            )?;
            u.send(this, "hidePartSlots", &[])?;
            u.set(
                u.get(this, "muzzleSlot")?,
                "visible",
                u.set(
                    u.get(this, "gripSlot")?,
                    "visible",
                    u.set(u.get(this, "secondSightSlot")?, "visible", Flag(false))?,
                )?,
            )?;
            u.set(
                u.get(this, "decalSlot2")?,
                "data",
                u.set(
                    u.get(this, "decalSlot1")?,
                    "data",
                    u.set(
                        u.get(this, "decalSlot")?,
                        "data",
                        u.set(u.get(this, "camoSlot")?, "data", Null)?,
                    )?,
                )?,
            )?;
            u.set(
                u.get(this, "muzzleSlot")?,
                "data",
                u.set(
                    u.get(this, "gripSlot")?,
                    "data",
                    u.set(u.get(this, "secondSightSlot")?, "data", Null)?,
                )?,
            )?;
            u.send(this, "showPlacement", &[])?;
        }
        Ok(Undefined)
    }

    fn item_updated(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if (((((!(u.truth(u.get(this, "visible")?)))
            || (u.compare(
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                Number(0.0),
                Comparison::Less,
            )))
            || (!(u.truth(u.get(this, "_data")?))))
            || (!(u.truth(item))))
            || (!u.equals(u.get(item, "itemId")?, u.path(this, &["_data", "itemId"])?)))
            || (!u.get(this, "_sandbox")?.missing())
        {
            return Ok(Undefined);
        }
        if !u.equals(
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
            u.get(item, "dictId")?,
        ) {
            u.send(this, "setData", &[item, Flag(false)])?;
            return Ok(Undefined);
        }
        u.set(this, "_data", item)?;
        u.send(this, "keepHeldAttachments", &[])?;
        u.send(this, "previewReticles", &[])?;
        Ok(Undefined)
    }

    fn keep_held_attachments(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut upgrade: Value;
        let mut held: Value;

        if !u.get(this, "_sandbox")?.missing() {
            return Ok(Undefined);
        }
        let upgrades = u.send(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "fitted",
            &[u.get(this, "_data")?],
        )?;
        {
            let iteration_values = u.send(this, "weaponAttachmentSlots", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                if u.has(slot, u.get(this, "_buying")?) {
                    continue;
                }
                held = Number(0.0);
                {
                    let iteration_values = upgrades;
                    for key_of in u.keys(iteration_values)? {
                        u.iteration()?;
                        upgrade = u.at(iteration_values, key_of)?;
                        if (u.truth(upgrade))
                            && (u.equals(
                                if u.get(upgrade, "param")?.missing() {
                                    Number(3.0)
                                } else {
                                    Number(f64::from(u.int(u.get(upgrade, "param")?)))
                                },
                                u.get(slot, "index")?,
                            ))
                        {
                            held = Number(f64::from(
                                u.int(Number(f64::from(u.int(u.get(upgrade, "id")?) as u32)))
                                    as u32,
                            ));
                            if u.equals(slot, u.get(this, "secondSightSlot")?) {
                                u.set(
                                    this,
                                    "_side",
                                    Number(f64::from(u.int(u.get(upgrade, "side")?))),
                                )?;
                            }
                        }
                    }
                }
                if u.equals(held, Number(0.0)) {
                    u.set(slot, "data", Null)?;
                } else if (!(u.truth(u.get(slot, "data")?)))
                    || (!u.equals(
                        Number(f64::from(u.int(u.path(slot, &["data", "itemId"])?) as u32)),
                        held,
                    ))
                {
                    u.set(slot, "data", u.send(this, "create_item", &[held])?)?;
                } else {
                    u.send(slot, "refreshReticle", &[])?;
                }
            }
        }
        u.send(this, "showPlacement", &[])?;
        Ok(Undefined)
    }

    fn weapon_attachment_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.list(&[
                u.get(this, "camoSlot")?,
                u.get(this, "secondSightSlot")?,
                u.get(this, "muzzleSlot")?,
                u.get(this, "gripSlot")?,
            ]),
            "concat",
            &[u.get(this, "partSlots")?],
        )
    }

    fn hide_part_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;

        {
            let iteration_values = u.get(this, "partSlots")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                u.set(slot, "visible", Flag(false))?;
            }
        }
        Ok(Undefined)
    }

    fn label_part_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut label: Value;

        {
            let iteration_values = u.get(this, "partSlots")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                label = u.coerce(
                    u.send(
                        u.class("survarium.item.WeaponParts")?,
                        "label",
                        &[
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                            u.get(slot, "index")?,
                        ],
                    )?,
                    Kind::String,
                );
                u.set(
                    slot,
                    "label",
                    if u.truth(label) {
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[label],
                        )?
                    } else {
                        u.text("")
                    },
                )?;
            }
        }
        Ok(Undefined)
    }

    fn size_pane(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let extra = Number(u.number(Value::arg(args, 0)));

        let mut part: Value;

        let pane: Value;
        if !(u.truth(u.get(this, "_frameArt")?)) {
            return Ok(Undefined);
        }
        let desk = Flag(u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?));
        let row = Number(u.number(if u.truth(desk) {
            u.get(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "DESK_BUTTON_ROW",
            )?
        } else {
            Number(0.0)
        }));
        u.set(
            u.get(this, "_frameArt")?,
            "height",
            u.add(&[u.get(this, "_frameHeight")?, extra, row]),
        )?;
        {
            let iteration_values = u.get(this, "_footerYs")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                part = key_of;
                u.set(
                    part,
                    "y",
                    u.plus(u.at(u.get(this, "_footerYs")?, part)?, extra),
                )?;
            }
        }
        u.set(
            u.get(this, "_footer")?,
            "height",
            u.plus(u.get(this, "_footerHeight")?, row),
        )?;
        u.set(u.get(this, "deskTake")?, "visible", desk)?;
        u.set(
            u.get(this, "deskTake")?,
            "y",
            u.path(this, &["btnCancel", "y"])?,
        )?;
        {
            let target_obj = u.get(this, "btnCancel")?;
            u.set(target_obj, "y", u.plus(u.get(target_obj, "y")?, row))?
        };
        let mut top = Number(u.number(u.send(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "columnTop",
            &[u.get(this, "_inventory")?],
        )?));
        if u.truth(desk) {
            pane = u.send(
                u.get(this, "container")?,
                "getBounds",
                &[u.get(this, "container")?],
            )?;
            u.set(
                u.get(this, "container")?,
                "scaleX",
                u.set(
                    u.get(this, "container")?,
                    "scaleY",
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            Number(1.0),
                            Number(
                                ((u.number(u.get(u.class("MainScene")?, "stageHeight")?)) - (36.0))
                                    / (u.number(u.get(pane, "height")?)),
                            ),
                        ],
                    )?,
                )?,
            )?;
            top = Number(
                (u.number(u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        top,
                        Number(
                            ((u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                                - ((u.number(u.get(pane, "height")?))
                                    * (u.number(u.path(this, &["container", "scaleY"])?))))
                                - (18.0),
                        ),
                    ],
                )?)) - ((u.number(u.get(pane, "top")?))
                    * (u.number(u.path(this, &["container", "scaleY"])?))),
            );
        } else if (u.compare(extra, Number(0.0), Comparison::Greater))
            && (u.compare(
                u.get(u.class("MainScene")?, "stageHeight")?,
                Number(0.0),
                Comparison::Greater,
            ))
        {
            top = Number(u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(4.0),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            top,
                            Number(
                                ((u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                                    - (u.number(u.path(this, &["_frameArt", "height"])?)))
                                    - (4.0),
                            ),
                        ],
                    )?,
                ],
            )?));
        }
        u.set(
            u.get(this, "container")?,
            "y",
            Number((u.number(top)) - (u.number(u.get(this, "y")?))),
        )?;
        Ok(Undefined)
    }

    fn wheel_attachments(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if (!(u.truth(u.path(this, &["_scroll", "visible"])?)))
            || (u.equals(u.get(event, "delta")?, Number(0.0)))
        {
            return Ok(Undefined);
        }
        u.send(event, "stopPropagation", &[])?;
        let from = Number(u.number(if u.truth(u.get(this, "_scrollTween")?) {
            Number(u.number(u.path(this, &["_scrollTween", "data"])?))
        } else {
            u.path(this, &["_scroll", "position"])?
        }));
        u.send(
            this,
            "scrollToRow",
            &[u.plus(
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (u.number(from))
                            / (u.number(
                                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?,
                            )),
                    )],
                )?,
                if u.compare(u.get(event, "delta")?, Number(0.0), Comparison::Less) {
                    Number(1.0)
                } else {
                    Number(-1.0)
                },
            )],
        )?;
        Ok(Undefined)
    }

    fn interrupt_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_scrollTween")?)) {
            return Ok(Undefined);
        }
        u.set(u.get(this, "_scrollTween")?, "paused", Flag(true))?;
        u.set(this, "_scrollTween", Null)?;
        Ok(Undefined)
    }

    fn finish_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_scrollTween")?)) {
            return Ok(Undefined);
        }
        let target = Number(u.number(u.path(this, &["_scrollTween", "data"])?));
        u.send(this, "interruptScroll", &[])?;
        u.set(u.get(this, "_scroll")?, "position", target)?;
        Ok(Undefined)
    }

    fn snap_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(this, &["_scroll", "visible"])?) {
            u.send(
                this,
                "scrollToRow",
                &[u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (u.number(u.path(this, &["_scroll", "position"])?))
                            / (u.number(
                                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?,
                            )),
                    )],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn scroll_to_row(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let row = Number(f64::from(u.int(Value::arg(args, 0))));

        let target = Number(f64::from(u.int(Number(
            (u.number(u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            row,
                            Number(
                                (u.number(u.path(this, &["_attachmentSlots", "length"])?))
                                    - (u.number(u.get(
                                        u.class("survarium.upgrade.UpgradeWindow")?,
                                        "ROWS",
                                    )?)),
                            ),
                        ],
                    )?,
                ],
            )?)) * (u.number(u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?)),
        ))));
        if (u.truth(u.get(this, "_scrollTween")?))
            && (u.equals(u.path(this, &["_scrollTween", "data"])?, target))
        {
            return Ok(Undefined);
        }
        u.send(this, "interruptScroll", &[])?;
        if u.equals(target, u.path(this, &["_scroll", "position"])?) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_scrollTween",
            u.construct(
                u.class("scaleform.clik.motion.Tween")?,
                &[
                    Number(500.0),
                    u.get(this, "_scroll")?,
                    u.record(&[("position", target)]),
                    u.record(&[
                        ("data", target),
                        (
                            "ease",
                            u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
                        ),
                        ("onComplete", u.get(this, "scrollDone")?),
                    ]),
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn scroll_done(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_scrollTween", Null)?;
        Ok(Undefined)
    }

    fn on_attachment_scroll(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(this, &["_scroll", "visible"])?) {
            u.send(this, "showAttachmentRows", &[])?;
        }
        Ok(Undefined)
    }

    fn show_attachment_rows(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut row: Value;
        if u.truth(u.get(this, "cardSlot")?) {
            u.send(this, "onItemOut", &[Null])?;
        }
        let top = u.at(u.get(this, "_slotPlaces")?, u.get(this, "decalSlot1")?)?;
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_attachmentSlots", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            slot = u.at(u.get(this, "_attachmentSlots")?, i)?;
            row = Number(
                (u.number(i))
                    - ((u.number(u.path(this, &["_scroll", "position"])?))
                        / (u.number(
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?,
                        ))),
            );
            u.set(slot, "visible", {
                let test = Flag(u.compare(row, Number(-1.0), Comparison::Greater));
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.compare(
                        row,
                        u.plus(
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROWS")?,
                            if u.truth(u.path(this, &["_scroll", "visible"])?) {
                                Number(
                                    (u.number(u.plus(
                                        u.get(
                                            u.class("survarium.upgrade.UpgradeWindow")?,
                                            "ATTACHMENTS_MIN_GAP",
                                        )?,
                                        u.get(
                                            u.class("survarium.upgrade.UpgradeWindow")?,
                                            "NEXT_SLOT",
                                        )?,
                                    ))) / (u.number(u.get(this, "_rowHeight")?)),
                                )
                            } else {
                                Number(0.0)
                            },
                        ),
                        Comparison::Less,
                    ))
                }
            })?;
            if u.truth(u.get(slot, "visible")?) {
                u.send(
                    this,
                    "placeSlot",
                    &[
                        slot,
                        u.list(&[
                            u.at(top, Number(0.0))?,
                            u.plus(
                                u.at(top, Number(1.0))?,
                                Number((u.number(row)) * (u.number(u.get(this, "_rowHeight")?))),
                            ),
                            u.at(top, Number(2.0))?,
                            u.at(top, Number(3.0))?,
                        ]),
                    ],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn reveal_attachment(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);

        if !(u.truth(u.path(this, &["_scroll", "visible"])?)) {
            return Ok(Undefined);
        }
        let i = Number(f64::from(u.int(u.send(
            u.get(this, "_attachmentSlots")?,
            "indexOf",
            &[slot],
        )?)));
        if u.compare(i, Number(0.0), Comparison::Less) {
            return Ok(Undefined);
        }
        u.send(this, "finishScroll", &[])?;
        let first = Number(
            (u.number(u.path(this, &["_scroll", "position"])?))
                / (u.number(u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?)),
        );
        if u.compare(i, first, Comparison::Less) {
            u.set(
                u.get(this, "_scroll")?,
                "position",
                Number(
                    (u.number(i))
                        * (u.number(
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?,
                        )),
                ),
            )?;
        } else if u.compare(
            u.plus(i, Number(1.0)),
            u.plus(
                first,
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROWS")?,
            ),
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_scroll")?,
                "position",
                Number(
                    (u.number(u.plus(
                        Number(
                            (u.number(i))
                                - (u.number(
                                    u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROWS")?,
                                )),
                        ),
                        Number(1.0),
                    ))) * (u
                        .number(u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?)),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn place_weapon_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "placeSlot",
            &[
                u.get(this, "decalSlot")?,
                u.at(u.get(this, "_slotPlaces")?, u.get(this, "decalSlot1")?)?,
            ],
        )?;
        u.send(
            this,
            "placeSlot",
            &[
                u.get(this, "decalSlot1")?,
                u.at(u.get(this, "_slotPlaces")?, u.get(this, "decalSlot")?)?,
            ],
        )?;
        u.send(
            this,
            "placeSlot",
            &[
                u.get(this, "decalSlot2")?,
                u.at(u.get(this, "_slotPlaces")?, u.get(this, "camoSlot")?)?,
            ],
        )?;
        let top = u.at(u.get(this, "_slotPlaces")?, u.get(this, "decalSlot1")?)?;
        let foot = Number(
            (u.number(u.get(u.class("survarium.upgrade.UpgradeWindow")?, "LABEL_BOTTOM")?))
                - (u.number(u.get(u.class("survarium.upgrade.UpgradeWindow")?, "SQUARE_TOP")?)),
        );
        let gap = Number(u.number(
            if u.compare(
                u.path(this, &["_attachmentSlots", "length"])?,
                Number(3.0),
                Comparison::Greater,
            ) {
                u.get(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "ATTACHMENTS_MIN_GAP",
                )?
            } else {
                Number(
                    ((u.number(u.at(
                        u.at(u.get(this, "_slotPlaces")?, u.get(this, "decalSlot")?)?,
                        Number(1.0),
                    )?)) - (u.number(u.at(top, Number(1.0))?)))
                        - (u.number(foot)),
                )
            },
        ));
        u.set(this, "_rowHeight", u.plus(foot, gap))?;
        let rows = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROWS")?,
                u.path(this, &["_attachmentSlots", "length"])?,
            ],
        )?)));
        let last = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["_attachmentSlots", "length"])?)) - (u.number(rows)),
        ))));
        let clip_height = Number(u.number(u.plus(
            Number((u.number(rows)) * (u.number(u.get(this, "_rowHeight")?))),
            if u.compare(last, Number(0.0), Comparison::Greater) {
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "NEXT_SLOT")?
            } else {
                Number(-(u.number(gap)))
            },
        )));
        u.set(
            this,
            "_attachmentsExtra",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(0.0),
                    Number(
                        (u.number(u.add(&[
                            u.at(top, Number(1.0))?,
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "SQUARE_TOP")?,
                            clip_height,
                        ]))) - (u.number(u.get(
                            u.class("survarium.upgrade.UpgradeWindow")?,
                            "ATTACHMENTS_BOTTOM",
                        )?)),
                    ),
                ],
            )?,
        )?;
        u.send(
            u.get(this, "_scroll")?,
            "setScrollProperties",
            &[
                Number(
                    (u.number(u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROWS")?))
                        * (u.number(
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?,
                        )),
                ),
                Number(0.0),
                Number(
                    (u.number(last))
                        * (u.number(
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?,
                        )),
                ),
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?,
            ],
        )?;
        u.set(
            u.get(this, "_scroll")?,
            "position",
            u.send(
                u.class("Math")?,
                "min",
                &[
                    u.path(this, &["_scroll", "position"])?,
                    Number(
                        (u.number(last))
                            * (u.number(
                                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROW_STEPS")?,
                            )),
                    ),
                ],
            )?,
        )?;
        if u.compare(last, Number(0.0), Comparison::Greater) {
            u.set(
                u.get(this, "_scroll")?,
                "x",
                Number((183.0) - (u.number(u.path(this, &["_inventory", "scrollBar", "width"])?))),
            )?;
            u.set(
                u.get(this, "_scroll")?,
                "y",
                u.plus(
                    u.at(top, Number(1.0))?,
                    u.get(u.class("survarium.upgrade.UpgradeWindow")?, "SQUARE_TOP")?,
                ),
            )?;
            u.send(
                u.get(this, "_scroll")?,
                "setSize",
                &[
                    u.path(this, &["_inventory", "scrollBar", "width"])?,
                    clip_height,
                ],
            )?;
            u.send(
                u.path(this, &["_rowMask", "graphics"])?,
                "beginFill",
                &[Number(0.0)],
            )?;
            u.send(
                u.path(this, &["_rowMask", "graphics"])?,
                "drawRect",
                &[
                    Number(0.0),
                    u.path(this, &["_scroll", "y"])?,
                    u.path(this, &["_scroll", "x"])?,
                    clip_height,
                ],
            )?;
            u.send(u.path(this, &["_rowMask", "graphics"])?, "endFill", &[])?;
            u.set(u.get(this, "_rowLayer")?, "mask", u.get(this, "_rowMask")?)?;
        }
        Ok(Undefined)
    }

    fn on_side_button(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let button = u.cast(
            u.get(event, "currentTarget")?,
            u.class("survarium.upgrade.SightButton")?,
        );
        let side = Number(f64::from(u.int(u.send(
            u.path(this, &["placement", "sideButtons"])?,
            "indexOf",
            &[button],
        )?)));
        if (((((((!(u.truth(u.path(this, &["placement", "visible"])?)))
            || (!(u.truth(button))))
            || (!(u.truth(u.get(button, "enabled")?))))
            || (u.compare(side, Number(0.0), Comparison::Less)))
            || (u.equals(side, u.get(this, "_side")?)))
            || (!(u.truth(u.get(this, "_data")?))))
            || (!(u.truth(u.path(this, &["secondSightSlot", "data"])?))))
            || (u.truth(u.path(this, &["decalControl", "visible"])?))
        {
            return Ok(Undefined);
        }
        u.set(this, "_side", side)?;
        u.send(this, "showPlacement", &[])?;
        if !u.get(this, "_sandbox")?.missing() {
            u.set(u.get(this, "_sandbox")?, "side", side)?;
            return Ok(Undefined);
        }
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "itemCall",
            &[
                u.text("srp_set_upgrade_value"),
                u.path(this, &["_data", "itemId"])?,
                Number(f64::from(
                    u.int(u.path(this, &["secondSightSlot", "data", "itemId"])?) as u32,
                )),
                u.send(
                    u.class("survarium.upgrade.SightPlace")?,
                    "value",
                    &[u.get(this, "_side")?],
                )?,
            ],
        )?;
        Ok(Undefined)
    }

    fn fitted_attachment(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        if ((((!(u.truth(u.get(this, "_data")?)))
            || (u.compare(
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                Number(0.0),
                Comparison::Less,
            )))
            || (!u.equals(
                u.get(this, "_page")?,
                u.get(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "PAGE_ATTACHMENTS",
                )?,
            )))
            || (u.compare(
                u.send(u.get(this, "_attachmentSlots")?, "indexOf", &[slot])?,
                Number(0.0),
                Comparison::Less,
            )))
            || (!(u.truth(u.get(slot, "data")?)))
        {
            return Ok(Null);
        }
        if !u.get(this, "_sandbox")?.missing() {
            return Ok(u.cast(
                u.send(u.get(this, "_sandbox")?, "heldIn", &[u.get(slot, "index")?])?,
                u.class("survarium.data.ItemData")?,
            ));
        }
        Ok(u.cast(
            u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "inventoryItem",
                &[Number(f64::from(
                    u.int(u.path(slot, &["data", "itemId"])?) as u32
                ))],
            )?,
            u.class("survarium.data.ItemData")?,
        ))
    }

    fn get_reticle_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(
            if (u.truth(u.get(this, "visible")?)) && (u.get(this, "_sandbox")?.missing()) {
                u.list(&[
                    u.send(this, "fittedAttachment", &[u.get(this, "camoSlot")?])?,
                    u.send(this, "fittedAttachment", &[u.get(this, "secondSightSlot")?])?,
                ])
            } else {
                u.list(&[])
            },
        )
    }

    fn column_right(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let inventory = Value::arg(args, 0);
        Ok(Number(u.number(
            if u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?) {
                Number((u.number(u.get(u.class("survarium.range.DeskMode")?, "listX")?)) - (28.0))
            } else {
                Number((u.number(u.get(inventory, "x")?)) - (6.0))
            },
        )))
    }

    fn column_top(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let inventory = Value::arg(args, 0);
        Ok(Number(u.number(u.plus(
            if u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?) {
                u.get(u.class("survarium.range.DeskMode")?, "listY")?
            } else {
                u.get(inventory, "y")?
            },
            Number(40.0),
        ))))
    }

    fn show_placement(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let room: Value;
        let second = u.send(this, "fittedAttachment", &[u.get(this, "secondSightSlot")?])?;
        let panel = u.get(this, "placement")?;
        u.set(panel, "visible", Flag(!second.missing()))?;
        if (u.truth(u.get(this, "_data")?))
            && (u.compare(
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                Number(0.0),
                Comparison::GreaterEqual,
            ))
        {
            u.set(u.get(this, "infoContainer")?, "visible", Flag(false))?;
            if ((u.truth(u.get(panel, "visible")?))
                || (u.truth(u.path(this, &["decalControl", "visible"])?)))
                || (!u.get(this, "_sandbox")?.missing())
            {
                u.set(u.get(this, "previewHint")?, "visible", Flag(false))?;
            } else {
                u.send(
                    u.get(this, "previewHint")?,
                    "place",
                    &[
                        Number(-(u.number(u.get(this, "x")?))),
                        u.path(this, &["container", "x"])?,
                        Number(
                            (u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                                - (u.number(u.get(this, "y")?)),
                        ),
                    ],
                )?;
            }
        }
        if u.truth(second) {
            u.send(
                panel,
                "show",
                &[
                    u.get(this, "_side")?,
                    u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "secondSightSides",
                        &[
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                            Number(f64::from(u.int(u.get(second, "dictId")?))),
                        ],
                    )?,
                ],
            )?;
            room = Number(u.number(u.plus(u.path(this, &["container", "x"])?, u.get(this, "x")?)));
            u.set(
                panel,
                "scaleX",
                u.set(
                    panel,
                    "scaleY",
                    u.send(
                        u.class("Math")?,
                        "min",
                        &[
                            Number(1.0),
                            Number(
                                (u.number(u.send(
                                    u.class("Math")?,
                                    "max",
                                    &[Number(1.0), Number((u.number(room)) - (48.0))],
                                )?)) / (896.0),
                            ),
                        ],
                    )?,
                )?,
            )?;
            u.set(
                panel,
                "x",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (((u.number(room)) - ((896.0) * (u.number(u.get(panel, "scaleX")?))))
                            / (2.0))
                            - (u.number(u.get(this, "x")?)),
                    )],
                )?,
            )?;
            u.set(
                panel,
                "y",
                u.send(
                    u.class("Math")?,
                    "round",
                    &[Number(
                        (((u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                            - (u.number(u.get(this, "y")?)))
                            - (96.0))
                            - ((56.0) * (u.number(u.get(panel, "scaleY")?))),
                    )],
                )?,
            )?;
        }
        u.send(this, "keepNeededParts", &[])?;
        u.send(this, "showSandboxPanel", &[])?;
        u.send(this, "showRangeStrip", &[])?;
        Ok(Undefined)
    }

    fn place_slot(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        let place = Value::arg(args, 1);
        u.set(slot, "x", u.at(place, Number(0.0))?)?;
        u.set(slot, "y", u.at(place, Number(1.0))?)?;
        u.set(slot, "scaleX", u.at(place, Number(2.0))?)?;
        u.set(slot, "scaleY", u.at(place, Number(3.0))?)?;
        Ok(Undefined)
    }

    fn restore_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            slot = u.at(u.get(this, "_slots")?, i)?;
            u.send(
                this,
                "placeSlot",
                &[slot, u.at(u.get(this, "_slotPlaces")?, slot)?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn show_page(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let page = Number(f64::from(u.int(Value::arg(args, 0))));
        let select_filter = Flag(u.truth(Value::arg(args, 1)));

        let mut slot: Value;

        let attachments = Flag(u.equals(
            page,
            u.get(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "PAGE_ATTACHMENTS",
            )?,
        ));

        let has_attachments = Flag(u.compare(
            u.path(this, &["_attachmentSlots", "length"])?,
            Number(0.0),
            Comparison::Greater,
        ));
        u.send(this, "finishScroll", &[])?;
        u.set(this, "_page", page)?;
        u.send(
            this,
            "sizePane",
            &[if u.truth(attachments) {
                u.get(this, "_attachmentsExtra")?
            } else {
                Number(0.0)
            }],
        )?;
        if u.truth(select_filter) {
            u.set(this, "_chosenSlot", Null)?;
        }
        {
            let iteration_values = u.send(this, "weaponAttachmentSlots", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                u.set(slot, "visible", Flag(false))?;
            }
        }
        u.set(u.get(this, "_scroll")?, "visible", {
            let test = attachments;
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.path(this, &["_attachmentSlots", "length"])?,
                    u.get(u.class("survarium.upgrade.UpgradeWindow")?, "ROWS")?,
                    Comparison::Greater,
                ))
            }
        })?;
        if u.truth(attachments) {
            u.send(this, "showAttachmentRows", &[])?;
        }
        u.send(this, "showPlacement", &[])?;
        u.set(u.get(this, "decalSlot")?, "visible", {
            let test = Flag(!(u.truth(attachments)));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.send(this, "weaponDecals", &[])?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            }
        })?;
        u.set(u.get(this, "decalSlot1")?, "visible", {
            let test = Flag(!(u.truth(attachments)));
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.send(this, "weaponDecals", &[])?,
                    Number(1.0),
                    Comparison::Greater,
                ))
            }
        })?;
        u.set(u.get(this, "decalSlot2")?, "visible", {
            let test = Flag(!(u.truth(attachments)));
            if !u.truth(test) {
                test
            } else {
                u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "hasCamouflageSlot",
                    &[u.get(this, "_data")?],
                )?
            }
        })?;
        if u.truth(u.get(this, "_separator")?) {
            u.set(
                u.get(this, "_separator")?,
                "visible",
                Flag(!(u.truth(attachments))),
            )?;
        }
        u.send(
            this,
            "showTitle",
            &[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[if u.truth(attachments) {
                        u.text("scope_window_title")
                    } else {
                        u.text("btn_upgrade_label")
                    }],
                )?,
                {
                    let test = has_attachments;
                    if !u.truth(test) {
                        test
                    } else {
                        u.get(this, "_hasAppearance")?
                    }
                },
            ],
        )?;
        u.send(this, "showNothingFits", &[])?;
        if ((u.truth(select_filter)) && (u.truth(u.get(this, "_inventory")?)))
            && (!(u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?)))
        {
            u.send(
                u.get(this, "_inventory")?,
                "selectCategory",
                &[
                    if u.truth(attachments) {
                        u.list(&[Number(22.0), Number(101.0), Number(102.0), Number(103.0)])
                    } else {
                        u.list(&[Number(25.0), Number(26.0)])
                    },
                    Flag(false),
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn armour_decals(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let slots = Number(f64::from(u.int(Number(f64::from(
            u.int(u.path(this, &["_data", "decalAvailable"])?),
        )))));
        Ok(Number(f64::from(u.int(
            if u.equals(
                Number(f64::from(u.int(u.path(this, &["_data", "category"])?))),
                Number(1.0),
            ) {
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        slots,
                        u.get(u.class("survarium.upgrade.UpgradeWindow")?, "HELMET_DECALS")?,
                    ],
                )?
            } else {
                slots
            },
        ))))
    }

    fn weapon_decals(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(f64::from(
                    u.int(u.path(this, &["_data", "decalAvailable"])?),
                )),
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "WEAPON_DECALS")?,
            ],
        )?))))
    }

    fn show_title(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let title = u.coerce(Value::arg(args, 0), Kind::String);
        let with_arrows = Flag(u.truth(Value::arg(args, 1)));
        u.send(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "fitText",
            &[
                u.path(this, &["container", "textField"])?,
                title,
                if u.truth(with_arrows) {
                    u.get(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "TITLE_WIDTH_BETWEEN_ARROWS",
                    )?
                } else {
                    u.get(u.class("survarium.upgrade.UpgradeWindow")?, "TITLE_WIDTH")?
                },
            ],
        )?;
        if u.truth(u.get(this, "_pagePrev")?) {
            u.set(
                u.get(this, "_pagePrev")?,
                "visible",
                u.set(u.get(this, "_pageNext")?, "visible", with_arrows)?,
            )?;
        }
        Ok(Undefined)
    }

    fn on_page_arrow(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((u.compare(
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
            Number(0.0),
            Comparison::Less,
        )) || (!(u.truth(u.get(this, "_data")?))))
            || (!((u.compare(
                u.path(this, &["_attachmentSlots", "length"])?,
                Number(0.0),
                Comparison::Greater,
            )) && (u.truth(u.get(this, "_hasAppearance")?))))
        {
            return Ok(Undefined);
        }
        u.send(
            this,
            "showPage",
            &[
                if u.equals(
                    u.get(this, "_page")?,
                    u.get(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "PAGE_ATTACHMENTS",
                    )?,
                ) {
                    u.get(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "PAGE_APPEARANCE",
                    )?
                } else {
                    u.get(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "PAGE_ATTACHMENTS",
                    )?
                },
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn add_page_arrow(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let x = Number(u.number(Value::arg(args, 0)));
        let point_right = Flag(u.truth(Value::arg(args, 1)));

        let arrow = u.construct(u.class("survarium.upgrade.PageArrow")?, &[])?;
        u.set(arrow, "pointRight", point_right)?;
        u.set(arrow, "x", x)?;
        u.set(
            arrow,
            "y",
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PAGE_ARROW_Y")?,
        )?;
        u.set(arrow, "visible", Flag(false))?;
        u.send(
            arrow,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onPageArrow")?],
        )?;
        u.send(u.get(this, "container")?, "addChild", &[arrow])?;
        Ok(arrow)
    }

    fn clean_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let slot_count = Number(f64::from(u.int(u.path(this, &["_slots", "length"])?)));
        let mut i = Number(0.0);

        while u.compare(i, slot_count, Comparison::Less) {
            u.iteration()?;
            slot = u.at(u.get(this, "_slots")?, i)?;
            u.set(slot, "data", Null)?;
            u.set(slot, "startData", Null)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn set_items_compatibility(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let pairs = Value::arg(args, 0);

        let mut pair: Value;
        let mut i = Number(0.0);

        while u.compare(i, u.get(pairs, "length")?, Comparison::Less) {
            u.iteration()?;
            pair = u.at(pairs, i)?;
            if !(u.truth(u.at(
                u.get(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "_itemsAgreements",
                )?,
                u.get(pair, "first_item_dict_id")?,
            )?)) {
                u.put(
                    u.get(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "_itemsAgreements",
                    )?,
                    u.get(pair, "first_item_dict_id")?,
                    u.construct(u.class("Array")?, &[])?,
                )?;
            }
            u.send(
                u.at(
                    u.get(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "_itemsAgreements",
                    )?,
                    u.get(pair, "first_item_dict_id")?,
                )?,
                "push",
                &[u.get(pair, "second_item_dict_id")?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn set_slots_restrictions(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let restrictions = Value::arg(args, 0);

        let mut restriction: Value;
        let mut i = Number(0.0);

        while u.compare(i, u.get(restrictions, "length")?, Comparison::Less) {
            u.iteration()?;
            restriction = u.at(restrictions, i)?;
            if !(u.truth(u.at(
                u.get(this, "_slotAgreements")?,
                u.get(restriction, "slot_id")?,
            )?)) {
                u.put(
                    u.get(this, "_slotAgreements")?,
                    u.get(restriction, "slot_id")?,
                    u.construct(u.class("Array")?, &[])?,
                )?;
            }
            u.send(
                u.at(
                    u.get(this, "_slotAgreements")?,
                    u.get(restriction, "slot_id")?,
                )?,
                "push",
                &[u.get(restriction, "category_id")?],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn select_ageements(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let category = Number(f64::from(u.int(Value::arg(args, 0))));
        let dict_id = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))),
        ));

        let mut target: Value;
        let mut slot: Value;
        let mut i = Number(0.0);
        if u.truth(u.path(this, &["_scroll", "visible"])?) {
            target = Null;
            {
                let iteration_values = u.get(this, "_attachmentSlots")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    slot = u.at(iteration_values, key_of)?;
                    if u.truth(u.send(this, "takes", &[slot, category, dict_id])?) {
                        target = slot;
                        if u.truth(u.get(slot, "visible")?) {
                            break;
                        }
                    }
                }
            }
            if u.truth(target) {
                u.send(this, "revealAttachment", &[target])?;
            }
        }

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(u.get(this, "_slots")?, i)?,
                "highlighted",
                u.send(
                    this,
                    "takes",
                    &[u.at(u.get(this, "_slots")?, i)?, category, dict_id],
                )?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn takes(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        let category = Number(f64::from(u.int(Value::arg(args, 1))));
        let dict_id = Number(f64::from(u.int(Value::arg(args, 2))));
        if (!(u.truth(u.get(slot, "enabled")?)))
            || (u.truth(if u.truth(u.path(this, &["_scroll", "visible"])?) {
                Flag(u.compare(
                    u.send(u.get(this, "_attachmentSlots")?, "indexOf", &[slot])?,
                    Number(0.0),
                    Comparison::Less,
                ))
            } else {
                Flag(!(u.truth(u.get(slot, "visible")?)))
            }))
        {
            return Ok(Flag(false));
        }
        Ok(Flag(u.truth({
            let test = u.send(this, "holdsHere", &[slot, category, dict_id])?;
            if !u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.compare(
                        u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                        Number(0.0),
                        Comparison::Less,
                    ));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(
                            u.send(this, "inTheWay", &[u.get(slot, "index")?, dict_id])?
                                .missing(),
                        )
                    }
                }
            }
        })))
    }

    fn holds_here(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        let category = Number(f64::from(u.int(Value::arg(args, 1))));
        let dict_id = Number(f64::from(u.int(Value::arg(args, 2))));
        if ((u.equals(category, Number(25.0))) && (u.truth(u.get(this, "_data")?)))
            && (!(u.truth(u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "camouflageGoesOn",
                &[u.get(this, "_data")?, dict_id],
            )?)))
        {
            return Ok(Flag(false));
        }
        if u.compare(
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
            Number(0.0),
            Comparison::GreaterEqual,
        ) {
            return Ok(Flag(u.truth({
                let test = Flag(u.equals(category, u.send(this, "weaponSlotCategory", &[slot])?));
                if !u.truth(test) {
                    test
                } else {
                    {
                        let test = Flag(!u.equals(category, Number(22.0)));
                        if u.truth(test) {
                            test
                        } else {
                            u.send(
                                u.class("survarium.upgrade.UpgradeWindow")?,
                                "slotTakes",
                                &[
                                    u.get(
                                        u.class("survarium.upgrade.UpgradeWindow")?,
                                        "hostDictId",
                                    )?,
                                    u.get(slot, "index")?,
                                    dict_id,
                                ],
                            )?
                        }
                    }
                }
            })));
        }
        Ok(Flag(u.truth({
            let test = Flag(u.truth(u.at(u.get(this, "_slotAgreements")?, u.get(slot, "index")?)?));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.equals(
                    u.send(
                        u.cast(
                            u.at(u.get(this, "_slotAgreements")?, u.get(slot, "index")?)?,
                            u.class("Array")?,
                        ),
                        "indexOf",
                        &[category],
                    )?,
                    Number(-1.0),
                ))
            }
        })))
    }

    fn slot_for(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let mut slot: Value;

        let mut i = Number(0.0);

        let mut first = Null;
        if u.truth(u.send(
            this,
            "holds",
            &[
                Null,
                Number(f64::from(u.int(u.get(item, "itemId")?) as u32)),
            ],
        )?) {
            return Ok(Null);
        }
        if (u.truth(u.get(this, "_chosenSlot")?))
            && (u.truth(u.send(
                this,
                "takes",
                &[
                    u.get(this, "_chosenSlot")?,
                    Number(f64::from(u.int(u.get(item, "category")?))),
                    Number(f64::from(u.int(u.get(item, "dictId")?))),
                ],
            )?))
        {
            return u.get(this, "_chosenSlot");
        }

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            slot = u.at(u.get(this, "_slots")?, i)?;
            if u.truth(u.send(
                this,
                "takes",
                &[
                    slot,
                    Number(f64::from(u.int(u.get(item, "category")?))),
                    Number(f64::from(u.int(u.get(item, "dictId")?))),
                ],
            )?) {
                if !(u.truth(u.get(slot, "data")?)) {
                    return Ok(slot);
                }
                if first.missing() {
                    first = slot;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(first)
    }

    fn deselect_ageements(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            if (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "enabled")?))
                || (u.equals(
                    u.get(u.at(u.get(this, "_slots")?, i)?, "highlighted")?,
                    Flag(true),
                ))
            {
                u.set(u.at(u.get(this, "_slots")?, i)?, "highlighted", Flag(false))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn close_popup(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "finishScroll", &[])?;
        u.send(this, "endSandbox", &[])?;
        u.set(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "hostDictId",
            Number(-1.0),
        )?;
        u.set(u.get(this, "rangeStrip")?, "visible", Flag(false))?;
        u.set(this, "_rangeItem", Number(0.0))?;
        u.set(this, "_chosenSlot", Null)?;
        if u.truth(u.path(this, &["decalControl", "visible"])?) {
            u.send(this, "onCancelDecalPosition", &[Null])?;
        } else {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CLOSE")?])?],
            )?;
        }
        u.set(
            u.get(this, "infoContainer")?,
            "visible",
            u.set(u.get(this, "previewHint")?, "visible", Flag(false))?,
        )?;
        Ok(Undefined)
    }

    fn accept_changes_item(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "acceptChanges", &[])?;
        Ok(Undefined)
    }

    fn create_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let item = u.send(u.get(this, "_inventory")?, "getInventoryItem", &[item_id])?;
        if !(u.truth(item)) {
            return Ok(Null);
        }
        let icon_container = if u.equals(u.get(item, "category")?, Number(26.0)) {
            u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("decals")],
            )?
        } else {
            if u.equals(u.get(item, "category")?, Number(22.0)) {
                u.send(
                    u.class("survarium.data.IconContainer")?,
                    "getInstance",
                    &[u.text("consumables")],
                )?
            } else {
                u.get(this, "_iconContainerBig")?
            }
        };
        let icon = u.send(icon_container, "getIcon", &[u.get(item, "iconId")?])?;
        if u.equals(u.get(item, "category")?, Number(22.0)) {
            u.set(icon, "scaleX", Number(0.55))?;
            u.set(icon, "scaleY", Number(0.55))?;
        }
        let drag_icon = u.send(
            u.cast(u.get(item, "dragIcon")?, u.class("survarium.core.Icon")?),
            "clone",
            &[],
        )?;
        Ok(u.record(&[
            ("itemId", u.get(item, "itemId")?),
            ("name", u.get(item, "name")?),
            ("icon", icon),
            ("dragIcon", drag_icon),
            ("attachedId", u.get(item, "slotTarget")?),
            ("category", u.get(item, "category")?),
        ]))
    }

    fn config_decal_slot(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        u.set(
            u.get(slot, "contentCanvas")?,
            "scaleX",
            u.set(u.get(slot, "contentCanvas")?, "scaleY", Number(1.1))?,
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut side_button: Value;
        let mut original: Value;

        let mut shape: Value;
        let mut attachment: Value;

        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(
            this,
            "btnCancel",
            u.path(this, &["container", "btnCancel"])?,
        )?;
        u.set(
            this,
            "decalSlot2",
            u.path(this, &["container", "decalSlot2"])?,
        )?;
        u.set(
            this,
            "decalSlot1",
            u.path(this, &["container", "decalSlot1"])?,
        )?;
        u.set(
            this,
            "decalSlot",
            u.path(this, &["container", "decalSlot"])?,
        )?;
        u.set(this, "camoSlot", u.path(this, &["container", "camoSlot"])?)?;
        u.set(
            this,
            "muzzleSlot",
            u.send(this, "addAttachmentSlot", &[Number(4.0)])?,
        )?;
        u.set(
            this,
            "gripSlot",
            u.send(this, "addAttachmentSlot", &[Number(5.0)])?,
        )?;
        u.set(
            this,
            "secondSightSlot",
            u.send(this, "addAttachmentSlot", &[Number(6.0)])?,
        )?;
        let mut part_slot = Number(f64::from(
            u.int(u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PART_FIRST")?),
        ));
        while u.compare(
            part_slot,
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PART_LAST")?,
            Comparison::LessEqual,
        ) {
            u.iteration()?;
            u.send(
                u.get(this, "partSlots")?,
                "push",
                &[u.send(this, "addAttachmentSlot", &[part_slot])?],
            )?;
            part_slot = Number(f64::from(u.int(Number((u.number(part_slot)) + 1.0))));
        }
        u.set(
            this,
            "placement",
            u.construct(u.class("survarium.upgrade.SecondSightPanel")?, &[])?,
        )?;
        {
            let iteration_values = u.path(this, &["placement", "sideButtons"])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                side_button = u.at(iteration_values, key_of)?;
                u.send(
                    side_button,
                    "addEventListener",
                    &[u.text("buttonClick"), u.get(this, "onSideButton")?],
                )?;
            }
        }
        u.send(this, "addChild", &[u.get(this, "placement")?])?;
        u.send(this, "addChild", &[u.get(this, "previewHint")?])?;
        u.set(
            this,
            "sandboxPanel",
            u.construct(u.class("survarium.upgrade.SandboxPanel")?, &[])?,
        )?;
        u.send(
            u.path(this, &["sandboxPanel", "prevRound"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onSandboxRound")?],
        )?;
        u.send(
            u.path(this, &["sandboxPanel", "nextRound"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onSandboxRound")?],
        )?;
        u.send(
            u.path(this, &["sandboxPanel", "resetButton"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onSandboxReset")?],
        )?;
        u.send(
            u.path(this, &["sandboxPanel", "goButton"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onSandboxGo")?],
        )?;
        u.send(this, "addChild", &[u.get(this, "sandboxPanel")?])?;
        u.set(
            this,
            "rangeStrip",
            u.construct(u.class("survarium.upgrade.RangeStrip")?, &[])?,
        )?;
        u.send(
            u.path(this, &["rangeStrip", "goButton"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onRangeGo")?],
        )?;
        u.send(
            u.path(this, &["rangeStrip", "picker", "prevRound"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onRangeRound")?],
        )?;
        u.send(
            u.path(this, &["rangeStrip", "picker", "nextRound"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onRangeRound")?],
        )?;
        u.send(this, "addChild", &[u.get(this, "rangeStrip")?])?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[
                u.path(this, &["container", "textField"])?,
                u.text("btn_upgrade_label"),
            ],
        )?;
        u.set(u.get(this, "infoContainer")?, "visible", Flag(false))?;
        u.set(u.get(this, "btnCancel")?, "enabled", Flag(true))?;
        u.set(u.get(this, "decalSlot")?, "index", Number(0.0))?;
        u.set(u.get(this, "decalSlot1")?, "index", Number(1.0))?;
        u.set(u.get(this, "decalSlot2")?, "index", Number(2.0))?;
        u.set(u.get(this, "camoSlot")?, "index", Number(3.0))?;
        u.send(this, "configDecalSlot", &[u.get(this, "decalSlot")?])?;
        u.send(this, "configDecalSlot", &[u.get(this, "decalSlot1")?])?;
        u.send(this, "configDecalSlot", &[u.get(this, "decalSlot2")?])?;
        u.set(u.get(this, "dropSlots")?, "visible", Flag(false))?;
        u.set(
            this,
            "_iconContainerBig",
            u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("camo_big")],
            )?,
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "onLocal")?, u.text("accept")],
        )?;
        u.send(
            u.get(this, "camoSlot")?,
            "setTransitionSize",
            &[Number(95.0), Number(105.0)],
        )?;
        u.send(
            u.get(this, "decalSlot")?,
            "setTransitionSize",
            &[Number(95.0), Number(105.0)],
        )?;
        u.send(
            u.get(this, "decalSlot1")?,
            "setTransitionSize",
            &[Number(95.0), Number(105.0)],
        )?;
        u.send(
            u.get(this, "decalSlot2")?,
            "setTransitionSize",
            &[Number(95.0), Number(105.0)],
        )?;
        u.send(
            u.get(this, "_slots")?,
            "push",
            &[
                u.get(this, "decalSlot")?,
                u.get(this, "decalSlot1")?,
                u.get(this, "decalSlot2")?,
                u.get(this, "camoSlot")?,
                u.get(this, "secondSightSlot")?,
                u.get(this, "muzzleSlot")?,
                u.get(this, "gripSlot")?,
            ],
        )?;
        u.set(
            this,
            "_slots",
            u.send(
                u.get(this, "_slots")?,
                "concat",
                &[u.get(this, "partSlots")?],
            )?,
        )?;
        u.set(
            this,
            "_slotPlaces",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        {
            let iteration_values = u.get(this, "_slots")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                original = u.at(iteration_values, key_of)?;
                u.put(
                    u.get(this, "_slotPlaces")?,
                    original,
                    u.list(&[
                        u.get(original, "x")?,
                        u.get(original, "y")?,
                        u.get(original, "scaleX")?,
                        u.get(original, "scaleY")?,
                    ]),
                )?;
            }
        }
        u.set(
            this,
            "_pagePrev",
            u.send(
                this,
                "addPageArrow",
                &[
                    u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PAGE_PREV_X")?,
                    Flag(false),
                ],
            )?,
        )?;
        u.set(
            this,
            "_pageNext",
            u.send(
                this,
                "addPageArrow",
                &[
                    u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PAGE_NEXT_X")?,
                    Flag(true),
                ],
            )?,
        )?;
        u.put(
            u.get(this, "_footerYs")?,
            u.get(this, "btnCancel")?,
            u.path(this, &["btnCancel", "y"])?,
        )?;
        let mut child = Number(0.0);

        while u.compare(
            child,
            u.path(this, &["container", "numChildren"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            shape = u.send(u.get(this, "container")?, "getChildAt", &[child])?;
            if ((!(u.is(shape, u.class("scaleform.clik.core.UIComponent")?)))
                && (u.compare(
                    u.get(shape, "height")?,
                    u.get(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "ATTACHMENTS_BOTTOM",
                    )?,
                    Comparison::GreaterEqual,
                )))
                && ((!(u.truth(u.get(this, "_frameArt")?)))
                    || (u.compare(
                        u.get(shape, "height")?,
                        u.path(this, &["_frameArt", "height"])?,
                        Comparison::Greater,
                    )))
            {
                u.set(this, "_frameArt", shape)?;
                u.set(this, "_frameHeight", u.get(shape, "height")?)?;
            }
            if (!(u.is(shape, u.class("scaleform.clik.core.UIComponent")?)))
                && (u.compare(
                    u.get(shape, "y")?,
                    u.get(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "ATTACHMENTS_BOTTOM",
                    )?,
                    Comparison::GreaterEqual,
                ))
            {
                u.put(u.get(this, "_footerYs")?, shape, u.get(shape, "y")?)?;
                if (!(u.truth(u.get(this, "_footer")?)))
                    || (u.compare(
                        u.get(shape, "height")?,
                        u.path(this, &["_footer", "height"])?,
                        Comparison::Greater,
                    ))
                {
                    u.set(this, "_footer", shape)?;
                }
            }
            if ((!(u.is(shape, u.class("scaleform.clik.core.UIComponent")?)))
                && (u.compare(
                    u.send(
                        u.class("Math")?,
                        "abs",
                        &[Number(
                            (u.number(u.get(shape, "y")?))
                                - (u.number(u.get(
                                    u.class("survarium.upgrade.UpgradeWindow")?,
                                    "SEPARATOR_Y",
                                )?)),
                        )],
                    )?,
                    Number(0.5),
                    Comparison::Less,
                )))
                && (u.compare(
                    u.get(shape, "height")?,
                    u.get(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "SEPARATOR_MAX_HEIGHT",
                    )?,
                    Comparison::Less,
                ))
            {
                u.set(this, "_separator", shape)?;
            }
            child = Number(f64::from(u.int(Number((u.number(child)) + 1.0))));
        }
        u.set(this, "_footerHeight", u.path(this, &["_footer", "height"])?)?;
        u.set(
            this,
            "deskTake",
            u.construct(u.class("SrvButtonSkinnedSk")?, &[])?,
        )?;
        u.set(u.get(this, "deskTake")?, "name", u.text("deskTake"))?;
        u.set(u.get(this, "deskTake")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "deskTake")?,
            "x",
            u.path(this, &["btnCancel", "x"])?,
        )?;
        u.send(
            u.get(this, "deskTake")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onSandboxGo")?],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "deskTake")?, u.text("st_srp_desk_take_short")],
        )?;
        u.send(
            u.get(this, "container")?,
            "addChild",
            &[u.get(this, "deskTake")?],
        )?;
        u.set(
            u.get(this, "_rowLayer")?,
            "mouseEnabled",
            u.set(u.get(this, "_rowMask")?, "mouseEnabled", Flag(false))?,
        )?;
        u.send(
            u.get(this, "container")?,
            "addChild",
            &[u.get(this, "_rowLayer")?],
        )?;
        u.send(
            u.get(this, "container")?,
            "addChild",
            &[u.get(this, "_rowMask")?],
        )?;
        u.set(
            this,
            "_nothingFits",
            u.send(
                u.class("survarium.upgrade.SightButton")?,
                "field",
                &[
                    u.get(this, "container")?,
                    u.text("sandboxNothingFits"),
                    Number(8.0),
                    u.plus(
                        Number(f64::from(u.int(u.at(
                            u.at(u.get(this, "_slotPlaces")?, u.get(this, "decalSlot1")?)?,
                            Number(1.0),
                        )?))),
                        Number(20.0),
                    ),
                    Number(168.0),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "_nothingFits")?,
            "multiline",
            u.set(u.get(this, "_nothingFits")?, "wordWrap", Flag(true))?,
        )?;
        u.set(u.get(this, "_nothingFits")?, "height", Number(120.0))?;
        u.set(u.get(this, "_nothingFits")?, "visible", Flag(false))?;
        {
            let iteration_values = u.send(this, "weaponAttachmentSlots", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                attachment = u.at(iteration_values, key_of)?;
                u.send(u.get(this, "_rowLayer")?, "addChild", &[attachment])?;
            }
        }
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onMouseItemClick")?,
            ],
        )?;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            u.send(
                u.at(u.get(this, "_slots")?, i)?,
                "addEventListener",
                &[u.text("drop"), u.get(this, "onItemDropped")?],
            )?;
            u.send(
                u.at(u.get(this, "_slots")?, i)?,
                "addEventListener",
                &[u.text("updated"), u.get(this, "onItemUpdated")?],
            )?;
            u.send(
                u.at(u.get(this, "_slots")?, i)?,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "onItemClicked")?],
            )?;
            u.send(
                u.at(u.get(this, "_slots")?, i)?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onItemMouseClicked")?,
                ],
            )?;
            u.send(
                u.at(u.get(this, "_slots")?, i)?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                    u.get(this, "onItemOver")?,
                ],
            )?;
            u.send(
                u.at(u.get(this, "_slots")?, i)?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_OUT")?,
                    u.get(this, "onItemOut")?,
                ],
            )?;
            i = Number(f64::from(u.int({
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                i
            }) as u32));
        }
        if u.truth(u.path(this, &["decalControl", "cancelDecalPosition"])?) {
            u.set(
                this,
                "cancelDecalPosition",
                u.path(this, &["decalControl", "cancelDecalPosition"])?,
            )?;
            u.set(u.get(this, "cancelDecalPosition")?, "visible", Flag(false))?;
            u.send(
                u.get(this, "cancelDecalPosition")?,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "onCancelDecalPosition")?],
            )?;
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "addButton",
                &[
                    u.get(this, "cancelDecalPosition")?,
                    u.text("btn_cancel_decal_edit"),
                ],
            )?;
        }
        u.set(
            this,
            "acceptDecalPosition",
            u.path(this, &["decalControl", "acceptDecalPosition"])?,
        )?;
        if u.truth(u.get(this, "parent")?) {
            u.send(
                u.get(this, "parent")?,
                "addChild",
                &[u.get(this, "decalControl")?],
            )?;
            u.send(
                u.get(this, "parent")?,
                "addChild",
                &[u.get(this, "infoContainer")?],
            )?;
            u.set(u.get(this, "infoContainer")?, "mouseEnabled", Flag(false))?;
        }
        u.set(u.get(this, "decalControl")?, "visible", Flag(false))?;
        u.set(u.get(this, "infoContainer")?, "visible", Flag(false))?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[
                u.path(this, &["decalControl", "decalLabel"])?,
                u.text("decal_editor_label"),
            ],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[
                u.path(this, &["decalControl", "decalDescr"])?,
                u.text("decal_editor_description"),
            ],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[
                u.get(this, "acceptDecalPosition")?,
                u.text("btn_accept_decal_edit"),
            ],
        )?;
        u.set(u.get(this, "acceptDecalPosition")?, "visible", Flag(false))?;
        u.set(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "instance",
            this,
        )?;
        Ok(Undefined)
    }

    fn on_item_mouse_clicked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let category: Value;

        let mouse: Value;

        let slot = u.cast(
            u.get(event, "currentTarget")?,
            u.class("survarium.upgrade.UpgradeSlot")?,
        );
        if !(u.truth(slot)) {
            return Ok(Undefined);
        }
        let kind = Number(f64::from(u.int(
            if u.compare(
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                Number(0.0),
                Comparison::GreaterEqual,
            ) {
                u.send(this, "attachmentFilter", &[slot])?
            } else {
                Number(-1.0)
            },
        )));
        if (u.compare(kind, Number(0.0), Comparison::GreaterEqual))
            && (!u.equals(u.path(event, &["target", "name"])?, u.text("btnDrop")))
        {
            mouse = u.cast(event, u.class("scaleform.gfx.MouseEventEx")?);
            if (u.truth(mouse)) && (u.equals(u.get(mouse, "buttonIdx")?, Number(1.0))) {
                if u.get(this, "_sandbox")?.missing() {
                    u.send(
                        u.get(this, "_inventory")?,
                        "showAttachmentMenu",
                        &[u.send(this, "fittedAttachment", &[slot])?, this],
                    )?;
                }
                return Ok(Undefined);
            }
            if u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?) {
                u.set(
                    this,
                    "_chosenSlot",
                    if u.equals(u.get(this, "_chosenSlot")?, slot) {
                        Null
                    } else {
                        slot
                    },
                )?;
                u.send(u.class("survarium.range.DeskMode")?, "filter", &[])?;
            } else {
                u.set(this, "_chosenSlot", slot)?;
                u.send(
                    u.get(this, "_inventory")?,
                    "selectCategory",
                    &[u.list(&[kind])],
                )?;
            }
        } else if (u.compare(
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
            Number(0.0),
            Comparison::GreaterEqual,
        )) && (!u.equals(u.path(event, &["target", "name"])?, u.text("btnDrop")))
        {
            u.send(
                u.get(this, "_inventory")?,
                "selectCategory",
                &[u.list(&[u.send(this, "weaponSlotCategory", &[slot])?])],
            )?;
        } else if (u.compare(
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
            Number(0.0),
            Comparison::Less,
        )) && (!(u.truth(u.get(slot, "data")?)))
        {
            category = Number(f64::from(u.int(Number(f64::from(
                u.int(u.at(u.get(this, "_slotAgreements")?, u.get(slot, "index")?)?),
            )))));
            u.send(
                u.get(this, "_inventory")?,
                "selectCategory",
                &[u.list(&[category])],
            )?;
        }
        Ok(Undefined)
    }

    fn attachment_filter(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        if u.compare(
            u.get(slot, "index")?,
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PART_FIRST")?,
            Comparison::GreaterEqual,
        ) {
            return Ok(Number(f64::from(u.int(Number(103.0)))));
        }
        Ok(Number(f64::from(u.int(
            if (u.equals(slot, u.get(this, "camoSlot")?))
                || (u.equals(slot, u.get(this, "secondSightSlot")?))
            {
                Number(22.0)
            } else {
                if u.equals(slot, u.get(this, "muzzleSlot")?) {
                    Number(101.0)
                } else {
                    if u.equals(slot, u.get(this, "gripSlot")?) {
                        Number(102.0)
                    } else {
                        Number(-1.0)
                    }
                }
            },
        ))))
    }

    fn weapon_slot_category(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        Ok(Number(f64::from(u.int(
            if u.equals(slot, u.get(this, "decalSlot2")?) {
                Number(25.0)
            } else {
                if ((((u.equals(slot, u.get(this, "camoSlot")?))
                    || (u.equals(slot, u.get(this, "secondSightSlot")?)))
                    || (u.equals(slot, u.get(this, "muzzleSlot")?)))
                    || (u.equals(slot, u.get(this, "gripSlot")?)))
                    || (u.compare(
                        u.get(slot, "index")?,
                        u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PART_FIRST")?,
                        Comparison::GreaterEqual,
                    ))
                {
                    Number(22.0)
                } else {
                    Number(26.0)
                }
            },
        ))))
    }

    fn add_attachment_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));

        let slot = u.construct(u.class("SrvModifierRendererSk")?, &[])?;
        u.set(
            slot,
            "name",
            if u.compare(
                index,
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PART_FIRST")?,
                Comparison::GreaterEqual,
            ) {
                u.plus(u.text("partSlot"), index)
            } else {
                if u.equals(index, Number(4.0)) {
                    u.text("muzzleSlot")
                } else {
                    if u.equals(index, Number(5.0)) {
                        u.text("gripSlot")
                    } else {
                        u.text("secondSightSlot")
                    }
                }
            },
        )?;
        u.set(slot, "index", index)?;
        u.set(slot, "x", u.path(this, &["camoSlot", "x"])?)?;
        u.set(slot, "y", u.path(this, &["camoSlot", "y"])?)?;
        u.set(slot, "visible", Flag(false))?;
        u.send(u.get(this, "container")?, "addChild", &[slot])?;
        u.send(slot, "setTransitionSize", &[Number(95.0), Number(105.0)])?;
        Ok(slot)
    }

    fn set_scale_mode(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn on_cancel_decal_position(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let _ = Value::arg(args, 0);
        if !(u.truth(u.get(this, "editData")?)) {
            return Ok(Undefined);
        }
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "itemCall",
            &[
                u.text("cancel_decal_edit"),
                u.path(this, &["_data", "itemId"])?,
                u.path(this, &["editData", "itemId"])?,
            ],
        )?;
        u.set(this, "editData", Null)?;
        u.send(this, "lockControls", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn on_accept_decal_position(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "editData")?)) {
            return Ok(Undefined);
        }
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "itemCall",
            &[
                u.text("accept_decal_edit"),
                u.path(this, &["_data", "itemId"])?,
                u.path(this, &["editData", "itemId"])?,
            ],
        )?;
        u.set(this, "editData", Null)?;
        u.send(this, "lockControls", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn lock_controls(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let locked = Flag(u.truth(Value::arg(args, 0)));
        let active_slot = args.get(1).copied().unwrap_or(Null);

        u.set(
            u.get(this, "btnAccept")?,
            "enabled",
            Flag(!(u.truth(locked))),
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "enabled",
            Flag(!(u.truth(locked))),
        )?;
        u.set(u.get(this, "decalControl")?, "visible", {
            let test = locked;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "visible")?
            }
        })?;
        u.set(
            u.get(this, "btnCancel")?,
            "visible",
            Flag(!(u.truth(u.path(this, &["decalControl", "visible"])?))),
        )?;
        u.set(u.get(this, "infoContainer")?, "visible", {
            let test = {
                let test = Flag(!(u.truth(locked)));
                if !u.truth(test) {
                    test
                } else {
                    u.get(this, "visible")?
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                    Number(0.0),
                    Comparison::Less,
                ))
            }
        })?;
        if u.compare(
            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
            Number(0.0),
            Comparison::GreaterEqual,
        ) {
            u.send(this, "showPlacement", &[])?;
        }
        u.set(this, "mouseChildren", Flag(!(u.truth(locked))))?;
        u.set(this, "mouseEnabled", Flag(!(u.truth(locked))))?;
        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.truth(locked) {
                if u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "btnChange")?) {
                    u.set(
                        u.get(u.at(u.get(this, "_slots")?, i)?, "btnChange")?,
                        "visible",
                        Flag(false),
                    )?;
                }
                if u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "btnDrop")?) {
                    u.set(
                        u.get(u.at(u.get(this, "_slots")?, i)?, "btnDrop")?,
                        "visible",
                        Flag(false),
                    )?;
                }
                if !u.equals(u.at(u.get(this, "_slots")?, i)?, active_slot) {
                    u.set(u.at(u.get(this, "_slots")?, i)?, "enabled", Flag(false))?;
                    u.set(u.at(u.get(this, "_slots")?, i)?, "alpha", Number(0.6))?;
                } else {
                    u.set(u.at(u.get(this, "_slots")?, i)?, "alpha", Number(1.0))?;
                    if u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "selectedBorder")?) {
                        u.set(
                            u.get(u.at(u.get(this, "_slots")?, i)?, "selectedBorder")?,
                            "visible",
                            Flag(true),
                        )?;
                    }
                    if (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "border")?))
                        && (u
                            .truth(u.path(u.at(u.get(this, "_slots")?, i)?, &["border", "inner"])?))
                    {
                        u.set(
                            u.path(u.at(u.get(this, "_slots")?, i)?, &["border", "inner"])?,
                            "visible",
                            Flag(true),
                        )?;
                    }
                }
            } else {
                if (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "border")?))
                    && (u.truth(u.path(u.at(u.get(this, "_slots")?, i)?, &["border", "inner"])?))
                {
                    u.set(
                        u.path(u.at(u.get(this, "_slots")?, i)?, &["border", "inner"])?,
                        "visible",
                        Flag(false),
                    )?;
                }
                if (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "btnChange")?))
                    && (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "data")?))
                {
                    u.set(
                        u.get(u.at(u.get(this, "_slots")?, i)?, "btnChange")?,
                        "visible",
                        Flag(true),
                    )?;
                }
                if (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "btnDrop")?))
                    && (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "data")?))
                {
                    u.set(
                        u.get(u.at(u.get(this, "_slots")?, i)?, "btnDrop")?,
                        "visible",
                        Flag(!(u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "kept")?))),
                    )?;
                }
                u.set(u.at(u.get(this, "_slots")?, i)?, "enabled", Flag(true))?;
                u.set(u.at(u.get(this, "_slots")?, i)?, "alpha", Number(1.0))?;
                if u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "selectedBorder")?) {
                    u.set(
                        u.get(u.at(u.get(this, "_slots")?, i)?, "selectedBorder")?,
                        "visible",
                        Flag(false),
                    )?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn on_item_clicked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let slot_data = u.path(event, &["currentTarget", "data"])?;
        if ((u.truth(slot_data)) && (u.equals(u.get(slot_data, "category")?, Number(26.0))))
            && (u.get(this, "_sandbox")?.missing())
        {
            if u.equals(u.path(event, &["target", "name"])?, u.text("btnDrop")) {
                return Ok(Undefined);
            }
            if (u.equals(u.path(event, &["target", "name"])?, u.text("btnChange")))
                && (!(u.truth(u.path(this, &["decalControl", "visible"])?)))
            {
                u.set(this, "editData", slot_data)?;
                u.send(
                    this,
                    "lockControls",
                    &[Flag(true), u.get(event, "currentTarget")?],
                )?;
                u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "itemCall",
                    &[
                        u.text("start_decal_edit"),
                        u.path(this, &["_data", "itemId"])?,
                        u.get(slot_data, "itemId")?,
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn on_local(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "decalSlot")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("decal_slot")],
            )?,
        )?;
        u.set(
            u.get(this, "decalSlot1")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("decal_slot")],
            )?,
        )?;
        u.set(
            u.get(this, "decalSlot2")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[
                    if u.compare(
                        u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                        Number(0.0),
                        Comparison::GreaterEqual,
                    ) {
                        u.text("camo_slot")
                    } else {
                        u.text("decal_slot")
                    },
                ],
            )?,
        )?;
        u.set(
            u.get(this, "camoSlot")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("camo_slot")],
            )?,
        )?;
        u.set(
            u.get(this, "muzzleSlot")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_muzzle_slot")],
            )?,
        )?;
        u.set(
            u.get(this, "gripSlot")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_grip_slot")],
            )?,
        )?;
        u.set(
            u.get(this, "secondSightSlot")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("st_srp_second_sight")],
            )?,
        )?;
        u.send(this, "labelPartSlots", &[])?;
        if (u.truth(u.get(this, "_data")?))
            && (u.compare(
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                Number(0.0),
                Comparison::GreaterEqual,
            ))
        {
            u.send(this, "showPlacement", &[])?;
            return Ok(Undefined);
        }
        u.set(
            u.path(this, &["infoContainer", "infoDescr"])?,
            "text",
            u.add(&[
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("modification_screen_hint")],
                )?,
                u.text("\x0a"),
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("modification_screen_edit_decal_hint")],
                )?,
            ]),
        )?;
        u.set(
            u.path(this, &["infoContainer", "background"])?,
            "height",
            u.plus(
                u.path(this, &["infoContainer", "infoDescr", "textHeight"])?,
                Number(24.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn on_mouse_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.equals(u.get(event, "buttonIdx")?, Number(0.0)) {
            return Ok(Undefined);
        }
        let slot = u.cast(
            u.get(event, "target")?,
            u.class("scaleform.clik.controls.DragSlot")?,
        );
        if (((!(u.truth(slot))) || (u.equals(u.get(slot, "enabled")?, Flag(false))))
            || (u.equals(u.get(slot, "dragEnabled")?, Flag(false))))
            || (u.get(slot, "data")?.missing())
        {
            return Ok(Undefined);
        }
        u.set(this, "_selectedItem", slot)?;
        Ok(Undefined)
    }

    fn drop_element(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "_selectedItem")?, "data", Null)?;
        Ok(Undefined)
    }

    fn on_item_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "cardItem", Null)?;
        u.set(this, "cardSlot", Null)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("survarium.upgrade.UpgradeWindow")?, "HIDE_CARD")?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn on_item_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let slot = u.cast(
            u.get(event, "currentTarget")?,
            u.class("survarium.upgrade.UpgradeSlot")?,
        );
        let item = if (u.truth(slot)) && (u.truth(u.get(slot, "data")?)) {
            if !u.get(this, "_sandbox")?.missing() {
                u.send(u.get(this, "_sandbox")?, "heldIn", &[u.get(slot, "index")?])?
            } else {
                u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "inventoryItem",
                    &[Number(f64::from(
                        u.int(u.path(slot, &["data", "itemId"])?) as u32
                    ))],
                )?
            }
        } else {
            Null
        };
        if !(u.truth(item)) {
            return Ok(Undefined);
        }
        u.set(this, "cardItem", item)?;
        u.set(this, "cardSlot", slot)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("survarium.upgrade.UpgradeWindow")?, "SHOW_CARD")?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn on_item_updated(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        u.set(this, "_upgrades", u.list(&[]))?;
        u.set(this, "_hasChanges", Flag(true))?;
        let slot = u.cast(
            u.get(event, "target")?,
            u.class("survarium.upgrade.UpgradeSlot")?,
        );
        let last_data = u.send(slot, "getLastData", &[])?;
        if !u.get(this, "_sandbox")?.missing() {
            if (!(u.truth(u.get(slot, "data")?)))
                && (!u
                    .send(u.get(this, "_sandbox")?, "heldIn", &[u.get(slot, "index")?])?
                    .missing())
            {
                u.send(
                    u.get(this, "_sandbox")?,
                    "put",
                    &[u.get(slot, "index")?, Null],
                )?;
            }
            u.send(this, "showPlacement", &[])?;
            return Ok(Undefined);
        }
        if (((u.truth(last_data)) && (!(u.truth(u.get(slot, "data")?))))
            && (!(u.truth(u.get(this, "_moving")?))))
            && (!(u.truth(u.send(
                this,
                "holds",
                &[
                    slot,
                    Number(f64::from(u.int(u.get(last_data, "itemId")?) as u32)),
                ],
            )?)))
        {
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "itemCall",
                &[
                    u.text("drop_upgrade_item"),
                    u.path(this, &["_data", "itemId"])?,
                    Number(f64::from(u.int(u.get(last_data, "itemId")?) as u32)),
                ],
            )?;
        }
        if u.equals(slot, u.get(this, "secondSightSlot")?) {
            u.send(this, "showPlacement", &[])?;
        }
        Ok(Undefined)
    }

    fn holds(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let except = Value::arg(args, 0);
        let item_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            if ((!u.equals(u.at(u.get(this, "_slots")?, i)?, except))
                && (u.truth(u.get(u.at(u.get(this, "_slots")?, i)?, "data")?)))
                && (u.equals(
                    Number(f64::from(
                        u.int(u.path(u.at(u.get(this, "_slots")?, i)?, &["data", "itemId"])?)
                            as u32,
                    )),
                    item_id,
                ))
            {
                return Ok(Flag(true));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Flag(false))
    }

    fn on_item_dropped(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !(u.truth(u.get(event, "dragData")?)) {
            return Ok(Undefined);
        }
        if !u.get(this, "_sandbox")?.missing() {
            u.send(
                this,
                "sandboxPut",
                &[
                    u.cast(
                        u.get(event, "target")?,
                        u.class("survarium.upgrade.UpgradeSlot")?,
                    ),
                    if u.is(
                        u.get(event, "dragData")?,
                        u.class("survarium.data.ItemData")?,
                    ) {
                        u.get(event, "dragData")?
                    } else {
                        u.path(event, &["dragData", "sandboxItem"])?
                    },
                ],
            )?;
            return Ok(Undefined);
        }
        if u.equals(
            Number(f64::from(
                u.int(u.path(event, &["dragData", "descriptor"])?),
            )),
            Number(200.0),
        ) {
            u.send(
                this,
                "buyInto",
                &[
                    u.cast(
                        u.get(event, "target")?,
                        u.class("survarium.upgrade.UpgradeSlot")?,
                    ),
                    u.get(event, "dragData")?,
                ],
            )?;
            return Ok(Undefined);
        }
        u.send(
            this,
            "put",
            &[
                u.cast(
                    u.get(event, "target")?,
                    u.class("survarium.upgrade.UpgradeSlot")?,
                ),
                Number(f64::from(
                    u.int(u.path(event, &["dragData", "itemId"])?) as u32
                )),
            ],
        )?;
        Ok(Undefined)
    }

    fn buy_into_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let ids = Value::arg(args, 0);
        if (((((ids.missing()) || (u.equals(u.get(ids, "length")?, Number(0.0))))
            || (!(u.truth(u.path(outer, &["window", "visible"])?))))
            || (!(u.truth(u.path(outer, &["window", "_data"])?))))
            || (!u.equals(
                Number(f64::from(
                    u.int(u.path(outer, &["window", "_data", "itemId"])?) as u32,
                )),
                u.get(outer, "weapon")?,
            )))
            || (!(u.truth(u.send(
                u.get(outer, "window")?,
                "takes",
                &[
                    u.get(outer, "slot")?,
                    Number(f64::from(u.int(u.path(outer, &["item", "category"])?))),
                    Number(f64::from(u.int(u.path(outer, &["item", "dictId"])?))),
                ],
            )?)))
        {
            return Ok(Undefined);
        }
        u.send(
            u.get(outer, "window")?,
            "put",
            &[
                u.get(outer, "slot")?,
                Number(f64::from(u.int(u.at(ids, Number(0.0))?) as u32)),
            ],
        )?;
        Ok(Undefined)
    }

    fn buy_into(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("slot", Value::arg(args, 0)),
            ("item", Value::arg(args, 1)),
            ("weapon", Number(0.0)),
            ("window", Null),
        ]);
        u.set(
            scope,
            "weapon",
            Number(f64::from(u.int(u.path(this, &["_data", "itemId"])?) as u32)),
        )?;
        u.set(scope, "window", this)?;
        u.send(
            u.get(this, "_inventory")?,
            "buyForWindow",
            &[u.get(scope, "item")?, u.bind(scope, buy_into_callback)],
        )?;
        Ok(Undefined)
    }

    fn bought_told_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let step = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.at(
            u.path(outer, &["window", "_buying"])?,
            u.get(outer, "slot")?,
        )? != u.get(outer, "itemId")?
        {
            return Ok(Undefined);
        }
        u.remove(
            u.path(outer, &["window", "_buying"])?,
            u.get(outer, "slot")?,
        )?;
        if ((u.equals(step, Number(2.0))) && (u.truth(u.path(outer, &["slot", "data"])?)))
            && (u.equals(
                Number(f64::from(
                    u.int(u.path(outer, &["slot", "data", "itemId"])?) as u32,
                )),
                u.get(outer, "itemId")?,
            ))
        {
            u.set(u.get(outer, "slot")?, "data", Null)?;
            u.send(u.get(outer, "window")?, "showPlacement", &[])?;
        }
        u.send(u.get(outer, "window")?, "showRangeStrip", &[])?;
        Ok(Undefined)
    }

    fn bought_told(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("slot", Value::arg(args, 0)),
            (
                "itemId",
                Number(f64::from(u.int(Value::arg(args, 1)) as u32)),
            ),
            ("window", Null),
        ]);
        u.set(scope, "window", this)?;
        Ok(u.bind(scope, bought_told_callback))
    }

    fn put(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        let item_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut other: Value;

        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_slots", "length"])?, Comparison::Less) {
            u.iteration()?;
            other = u.at(u.get(this, "_slots")?, i)?;
            if (u.truth(u.get(other, "data")?))
                && (u.equals(u.path(other, &["data", "itemId"])?, item_id))
            {
                u.set(this, "_moving", Flag(true))?;
                u.send(other, "dropSlot", &[])?;
                u.set(this, "_moving", Flag(false))?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        let item = u.send(this, "create_item", &[item_id])?;
        if item.missing() {
            return Ok(Undefined);
        }
        u.send(this, "revealAttachment", &[slot])?;
        if (u.equals(slot, u.get(this, "secondSightSlot")?)) && (!(u.truth(u.get(slot, "data")?))) {
            u.set(this, "_side", Number(0.0))?;
        }
        u.send(slot, "setData", &[item])?;
        u.send(this, "showPlacement", &[])?;
        u.remove(u.get(this, "_buying")?, slot)?;
        if u.truth(u.send(u.class("survarium.data.Guesses")?, "guessedId", &[item_id])?) {
            u.put(u.get(this, "_buying")?, slot, item_id)?;
            u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "itemCallTold",
                &[
                    u.send(this, "boughtTold", &[slot, item_id])?,
                    u.text("relocate_upgrade_item"),
                    u.path(this, &["_data", "itemId"])?,
                    item_id,
                    Number(f64::from(u.int(u.get(slot, "index")?) as u32)),
                ],
            )?;
            return Ok(Undefined);
        }
        u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "itemCall",
            &[
                u.text("relocate_upgrade_item"),
                u.path(this, &["_data", "itemId"])?,
                Number(f64::from(u.int(u.path(slot, &["data", "itemId"])?) as u32)),
                Number(f64::from(u.int(u.get(slot, "index")?) as u32)),
            ],
        )?;
        Ok(Undefined)
    }

    fn open_sandbox(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon = Value::arg(args, 0);
        let start = args.get(1).copied().unwrap_or(Null);

        u.send(this, "endSandbox", &[])?;
        u.set(
            this,
            "_sandbox",
            u.send(this, "sandboxFor", &[weapon, start])?,
        )?;
        if u.get(this, "_sandbox")?.missing() {
            return Ok(Undefined);
        }
        u.send(u.get(this, "_sandbox")?, "begin", &[])?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[
                    if u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?) {
                        u.text("st_srp_rooms_back")
                    } else {
                        u.text("close")
                    },
                ],
            )?,
        )?;
        let shown = if u.truth(u.path(this, &["_sandbox", "owned"])?) {
            u.cast(
                u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "inventoryItem",
                    &[u.path(this, &["_sandbox", "owned"])?],
                )?,
                u.class("survarium.data.ItemData")?,
            )
        } else {
            weapon
        };
        u.send(
            this,
            "setData",
            &[
                shown,
                Flag(true),
                u.get(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "PAGE_ATTACHMENTS",
                )?,
            ],
        )?;
        Ok(Undefined)
    }

    fn sandbox_for(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let weapon = Value::arg(args, 0);
        let start = args.get(1).copied().unwrap_or(Null);

        let fit: Value;

        let mut held = u.record(&[]);
        let mut side = Number(0.0);
        let owned = if ((u.truth(weapon))
            && (u.compare(
                u.get(weapon, "descriptor")?,
                Number(100.0),
                Comparison::LessEqual,
            )))
            && (!(u.truth(u.send(
                u.class("survarium.data.Guesses")?,
                "guessedId",
                &[Number(f64::from(u.int(u.get(weapon, "itemId")?) as u32))],
            )?))) {
            u.cast(
                u.send(
                    u.class("survarium.upgrade.UpgradeWindow")?,
                    "inventoryItem",
                    &[Number(f64::from(u.int(u.get(weapon, "itemId")?) as u32))],
                )?,
                u.class("survarium.data.ItemData")?,
            )
        } else {
            Null
        };
        let shown = if !owned.missing() { owned } else { weapon };
        if (shown.missing())
            || (!(u.truth(u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "isWeaponCategory",
                &[Number(f64::from(u.int(u.get(shown, "category")?)))],
            )?)))
        {
            return Ok(Null);
        }
        if !start.missing() {
            held = u.get(start, "held")?;
            side = Number(f64::from(
                u.int(Number(f64::from(u.int(u.get(start, "side")?)))),
            ));
        } else if !owned.missing() {
            fit = u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "savedFit",
                &[owned],
            )?;
            held = u.get(fit, "held")?;
            side = Number(f64::from(
                u.int(Number(f64::from(u.int(u.get(fit, "side")?)))),
            ));
        }
        let dict_id = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(shown, "dictId")?)))),
        ));
        u.construct(
            u.class("survarium.range.RangeSandbox")?,
            &[
                dict_id,
                if !owned.missing() {
                    Number(f64::from(u.int(u.get(owned, "itemId")?) as u32))
                } else {
                    Number(0.0)
                },
                held,
                side,
                if u.truth(u.get(this, "_inventory")?) {
                    u.send(u.get(this, "_inventory")?, "roundsFor", &[dict_id])?
                } else {
                    u.list(&[])
                },
                if !start.missing() {
                    Number(f64::from(u.int(u.get(start, "round")?)))
                } else {
                    u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "kitRound",
                        &[dict_id],
                    )?
                },
            ],
        )
    }

    fn saved_fit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let owned = Value::arg(args, 0);

        let mut slot: Value;
        let mut item: Value;
        let mut upgrade: Value;
        let held = u.record(&[]);
        let mut side = Number(0.0);

        {
            let iteration_values = u.send(this, "fitted", &[owned])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                upgrade = u.at(iteration_values, key_of)?;
                slot = Number(f64::from(u.int(if upgrade.missing() {
                    Number(-1.0)
                } else {
                    if u.get(upgrade, "param")?.missing() {
                        Number(3.0)
                    } else {
                        Number(f64::from(u.int(u.get(upgrade, "param")?)))
                    }
                })));
                item = if u.compare(slot, Number(3.0), Comparison::GreaterEqual) {
                    u.send(
                        this,
                        "inventoryItem",
                        &[Number(f64::from(u.int(u.get(upgrade, "id")?) as u32))],
                    )?
                } else {
                    Null
                };
                if !item.missing() {
                    u.put(held, slot, item)?;
                    if u.equals(slot, Number(6.0)) {
                        side = Number(f64::from(
                            u.int(Number(f64::from(u.int(u.get(upgrade, "side")?)))),
                        ));
                    }
                }
            }
        }
        Ok(u.record(&[("held", held), ("side", side)]))
    }

    fn end_sandbox(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let ended = u.get(this, "_sandbox")?;
        if ended.missing() {
            return Ok(Undefined);
        }
        u.set(this, "_sandbox", Null)?;
        if u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?) {
            u.set(
                u.get(this, "container")?,
                "scaleX",
                u.set(u.get(this, "container")?, "scaleY", Number(1.0))?,
            )?;
        }
        u.send(ended, "end", &[])?;
        u.set(u.get(this, "sandboxPanel")?, "visible", Flag(false))?;
        u.set(u.get(this, "_nothingFits")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("confirm")],
            )?,
        )?;
        Ok(Undefined)
    }

    fn get_sandbox_open(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.truth(u.get(this, "instance")?));
            if !u.truth(test) {
                test
            } else {
                Flag(!u.path(this, &["instance", "_sandbox"])?.missing())
            }
        })))
    }

    fn sandbox_takes(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        if !(u.truth(u.get(this, "sandboxOpen")?)) {
            return Ok(Flag(false));
        }
        if ((u.truth(item)) && (u.truth(u.path(this, &["instance", "visible"])?)))
            && (!(u.truth(u.path(this, &["instance", "decalControl", "visible"])?)))
        {
            u.send(u.get(this, "instance")?, "sandboxPick", &[item])?;
        }
        Ok(Flag(true))
    }

    fn sandbox_lists(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = {
                        let test = {
                            let test = u.get(this, "sandboxOpen")?;
                            if !u.truth(test) {
                                test
                            } else {
                                u.path(this, &["instance", "visible"])?
                            }
                        };
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.compare(
                                u.get(this, "hostDictId")?,
                                Number(0.0),
                                Comparison::GreaterEqual,
                            ))
                        }
                    };
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.truth(item))
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.equals(
                        Number(f64::from(u.int(u.get(item, "category")?))),
                        Number(22.0),
                    ))
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.send(
                    this,
                    "fits",
                    &[
                        u.get(this, "hostDictId")?,
                        Number(f64::from(u.int(u.get(item, "dictId")?))),
                    ],
                )?
            }
        })))
    }

    fn kit_round(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let weapon_dict_id = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut effects = Null;
        let mut round = Null;
        match (|| -> Reply<Option<Value>> {
            effects = if !u
                .get(u.class("survarium.player.LocalPlayerProfile")?, "me")?
                .missing()
            {
                u.send(
                    u.get(u.class("survarium.player.LocalPlayerProfile")?, "me")?,
                    "matchEffects",
                    &[],
                )?
            } else {
                Null
            };
            round = if !effects.missing() {
                u.send(effects, "roundOf", &[weapon_dict_id])?
            } else {
                Null
            };
            Ok(Some(Number(f64::from(u.int(if !round.missing() {
                Number(f64::from(u.int(u.get(round, "id")?)))
            } else {
                Number(0.0)
            })))))
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Number(0.0))
    }

    fn show_sandbox(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut held: Value;

        {
            let iteration_values = u.send(this, "weaponAttachmentSlots", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                held = u.send(u.get(this, "_sandbox")?, "heldIn", &[u.get(slot, "index")?])?;
                u.set(
                    slot,
                    "data",
                    if !held.missing() {
                        u.send(this, "sandboxSlotData", &[held])?
                    } else {
                        Null
                    },
                )?;
                u.set(slot, "startData", Null)?;
            }
        }
        u.set(this, "_side", u.path(this, &["_sandbox", "side"])?)?;
        Ok(Undefined)
    }

    fn sandbox_slot_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let scope_ = Flag(u.equals(
            Number(f64::from(u.int(u.get(item, "category")?))),
            Number(22.0),
        ));
        let icon_container = if u.truth(scope_) {
            u.send(
                u.class("survarium.data.IconContainer")?,
                "getInstance",
                &[u.text("consumables")],
            )?
        } else {
            u.get(this, "_iconContainerBig")?
        };
        let icon = u.send(icon_container, "getIcon", &[u.get(item, "iconId")?])?;
        if u.truth(scope_) {
            u.set(icon, "scaleX", Number(0.55))?;
            u.set(icon, "scaleY", Number(0.55))?;
        }
        Ok(u.record(&[
            (
                "itemId",
                if u.compare(
                    Number(f64::from(u.int(u.get(item, "descriptor")?))),
                    Number(100.0),
                    Comparison::LessEqual,
                ) {
                    Number(f64::from(u.int(u.get(item, "itemId")?) as u32))
                } else {
                    Number(0.0)
                },
            ),
            ("dictId", Number(f64::from(u.int(u.get(item, "dictId")?)))),
            ("name", u.get(item, "name")?),
            ("icon", icon),
            (
                "dragIcon",
                if u.is(u.get(item, "dragIcon")?, u.class("survarium.core.Icon")?) {
                    u.send(
                        u.cast(u.get(item, "dragIcon")?, u.class("survarium.core.Icon")?),
                        "clone",
                        &[],
                    )?
                } else {
                    u.send(icon_container, "getIcon", &[u.get(item, "iconId")?])?
                },
            ),
            ("attachedId", Number(0.0)),
            ("category", u.get(item, "category")?),
            ("sandboxItem", item),
        ]))
    }

    fn sandbox_pick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);

        let mut each: Value;
        let category = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(item, "category")?)))),
        ));
        let dict_id = Number(f64::from(
            u.int(Number(f64::from(u.int(u.get(item, "dictId")?)))),
        ));
        let mut slot = Null;
        let mut first = Null;

        if (u.truth(u.get(this, "_chosenSlot")?))
            && (u.truth(u.send(
                this,
                "takes",
                &[u.get(this, "_chosenSlot")?, category, dict_id],
            )?))
        {
            return Ok(Flag(u.truth(u.send(
                this,
                "sandboxPut",
                &[u.get(this, "_chosenSlot")?, item],
            )?)));
        }
        {
            let iteration_values = u.send(this, "weaponAttachmentSlots", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                each = u.at(iteration_values, key_of)?;
                if u.equals(
                    u.send(u.get(this, "_sandbox")?, "dictIn", &[u.get(each, "index")?])?,
                    dict_id,
                ) {
                    return Ok(Flag(false));
                }
            }
        }
        {
            let iteration_values = u.send(this, "weaponAttachmentSlots", &[])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                each = u.at(iteration_values, key_of)?;
                if u.truth(u.send(this, "takes", &[each, category, dict_id])?) {
                    if !(u.truth(u.get(each, "data")?)) {
                        slot = each;
                        break;
                    }
                    if first.missing() {
                        first = each;
                    }
                }
            }
        }
        Ok(Flag(u.truth(u.send(
            this,
            "sandboxPut",
            &[if !slot.missing() { slot } else { first }, item],
        )?)))
    }

    fn sandbox_put(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        let item = Value::arg(args, 1);

        if (((slot.missing()) || (item.missing()))
            || (u.compare(
                u.send(u.get(this, "_attachmentSlots")?, "indexOf", &[slot])?,
                Number(0.0),
                Comparison::Less,
            )))
            || (!(u.truth(u.send(
                this,
                "takes",
                &[
                    slot,
                    Number(f64::from(u.int(u.get(item, "category")?))),
                    Number(f64::from(u.int(u.get(item, "dictId")?))),
                ],
            )?)))
        {
            return Ok(Flag(false));
        }
        let held = u.send(u.get(this, "_sandbox")?, "heldIn", &[u.get(slot, "index")?])?;
        if (!held.missing())
            && (u.equals(
                Number(f64::from(u.int(u.get(held, "dictId")?))),
                Number(f64::from(u.int(u.get(item, "dictId")?))),
            ))
        {
            return Ok(Flag(false));
        }
        u.send(this, "revealAttachment", &[slot])?;
        u.send(
            u.get(this, "_sandbox")?,
            "put",
            &[u.get(slot, "index")?, item],
        )?;
        u.set(this, "_side", u.path(this, &["_sandbox", "side"])?)?;
        u.send(
            slot,
            "setData",
            &[u.send(this, "sandboxSlotData", &[item])?],
        )?;
        u.send(this, "showPlacement", &[])?;
        Ok(Flag(true))
    }

    fn sandbox_go(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?) {
            return Ok(Flag(u.truth(u.send(
                u.class("survarium.range.DeskMode")?,
                "pick",
                &[u.get(this, "_sandbox")?],
            )?)));
        }
        if (u.get(this, "_sandbox")?.missing())
            || (!(u.truth(u.send(u.class("survarium.range.RangeLaunch")?, "canGo", &[])?)))
        {
            return Ok(Flag(false));
        }
        let text = u.coerce(u.send(u.get(this, "_sandbox")?, "text", &[])?, Kind::String);
        u.send(this, "closePopup", &[])?;
        Ok(Flag(u.truth(u.send(
            u.class("survarium.range.RangeLaunch")?,
            "start",
            &[text],
        )?)))
    }

    fn range_offered(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((((u.get(this, "_data")?.missing())
            || (u.compare(
                u.get(u.class("survarium.upgrade.UpgradeWindow")?, "hostDictId")?,
                Number(0.0),
                Comparison::Less,
            )))
            || (!u.get(this, "_sandbox")?.missing()))
            || (u.truth(u.path(this, &["decalControl", "visible"])?)))
            || (u.get(this, "_inventory")?.missing())
        {
            return Ok(Flag(false));
        }
        let item_id = Number(f64::from(u.int(Number(f64::from(
            u.int(u.path(this, &["_data", "itemId"])?) as u32,
        ))) as u32));
        if ((u.equals(item_id, Number(0.0)))
            || (u.truth(u.send(u.class("survarium.data.Guesses")?, "guessedId", &[item_id])?)))
            || (!(u.truth(u.send(u.get(this, "_inventory")?, "owns", &[item_id])?)))
        {
            return Ok(Flag(false));
        }
        {
            let iteration_values = u.get(this, "_buying")?;
            if let Some(key_of) = u.keys(iteration_values)?.into_iter().next() {
                u.iteration()?;
                _ = key_of;
                return Ok(Flag(false));
            }
        }
        Ok(Flag(u.truth(u.send(
            u.class("survarium.range.RangeEntry")?,
            "offered",
            &[u.get(this, "_data")?],
        )?)))
    }

    fn show_range_strip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let dict_id: Value;
        let start: Value;

        let strip = u.get(this, "rangeStrip")?;
        if strip.missing() {
            return Ok(Undefined);
        }
        if !(u.truth(u.send(this, "rangeOffered", &[])?)) {
            u.set(strip, "visible", Flag(false))?;
            return Ok(Undefined);
        }
        let item_id = Number(f64::from(u.int(Number(f64::from(
            u.int(u.path(this, &["_data", "itemId"])?) as u32,
        ))) as u32));
        if !u.equals(u.get(this, "_rangeItem")?, item_id) {
            dict_id = Number(f64::from(u.int(Number(f64::from(
                u.int(u.path(this, &["_data", "dictId"])?),
            )))));
            start = u.construct(
                u.class("survarium.range.RangeSandbox")?,
                &[
                    dict_id,
                    item_id,
                    u.record(&[]),
                    Number(0.0),
                    if u.truth(u.get(this, "_inventory")?) {
                        u.send(u.get(this, "_inventory")?, "roundsFor", &[dict_id])?
                    } else {
                        u.list(&[])
                    },
                    u.send(
                        u.class("survarium.upgrade.UpgradeWindow")?,
                        "kitRound",
                        &[dict_id],
                    )?,
                ],
            )?;
            u.set(this, "_rangeItem", item_id)?;
            u.set(this, "_rangeRounds", u.get(start, "rounds")?)?;
            u.set(this, "_rangeRound", u.get(start, "round")?)?;
        }
        u.send(
            strip,
            "show",
            &[
                u.get(this, "_rangeRound")?,
                u.path(this, &["_rangeRounds", "length"])?,
            ],
        )?;
        let room = Number(u.number(u.plus(u.path(this, &["container", "x"])?, u.get(this, "x")?)));
        let scale = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(1.0),
                Number(
                    (u.number(u.send(
                        u.class("Math")?,
                        "max",
                        &[Number(1.0), Number((u.number(room)) - (48.0))],
                    )?)) / (896.0),
                ),
            ],
        )?));
        u.set(strip, "scaleX", u.set(strip, "scaleY", scale)?)?;
        u.set(
            strip,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (((u.number(room)) - ((740.0) * (u.number(scale)))) / (2.0))
                        - (u.number(u.get(this, "x")?)),
                )],
            )?,
        )?;
        let bottom = Number(
            (u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                - (u.number(u.get(this, "y")?)),
        );
        let band = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                Number(((u.number(bottom)) - (96.0)) - ((56.0) * (u.number(scale)))),
                Number((u.number(bottom)) - (119.0)),
            ],
        )?));
        u.set(
            strip,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    ((u.number(band)) - (8.0))
                        - ((u.number(u.get(u.class("survarium.upgrade.RangeStrip")?, "HEIGHT")?))
                            * (u.number(scale))),
                )],
            )?,
        )?;
        Ok(Undefined)
    }

    fn range_go(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.send(this, "rangeOffered", &[])?)) {
            u.send(this, "showRangeStrip", &[])?;
            return Ok(Flag(false));
        }
        let text = u.coerce(u.send(this, "rangeText", &[])?, Kind::String);
        u.send(this, "closePopup", &[])?;
        Ok(Flag(u.truth(u.send(
            u.class("survarium.range.RangeLaunch")?,
            "start",
            &[text],
        )?)))
    }

    fn range_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut owned = u.cast(
            u.send(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "inventoryItem",
                &[Number(f64::from(
                    u.int(u.path(this, &["_data", "itemId"])?) as u32,
                ))],
            )?,
            u.class("survarium.data.ItemData")?,
        );
        if owned.missing() {
            owned = u.get(this, "_data")?;
        }
        let fit = u.send(
            u.class("survarium.upgrade.UpgradeWindow")?,
            "savedFit",
            &[owned],
        )?;
        Ok(u.coerce(
            u.send(
                u.construct(
                    u.class("survarium.range.RangeSandbox")?,
                    &[
                        Number(f64::from(u.int(u.get(owned, "dictId")?))),
                        Number(f64::from(u.int(u.get(owned, "itemId")?) as u32)),
                        u.get(fit, "held")?,
                        Number(f64::from(u.int(u.get(fit, "side")?))),
                        u.get(this, "_rangeRounds")?,
                        u.get(this, "_rangeRound")?,
                    ],
                )?,
                "text",
                &[],
            )?,
            Kind::String,
        ))
    }

    fn get_range_round(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_rangeRound")?))))
    }

    fn on_range_go(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "rangeGo", &[])?;
        Ok(Undefined)
    }

    fn on_range_round(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let count = Number(f64::from(u.int(u.path(this, &["_rangeRounds", "length"])?)));
        if (u.equals(count, Number(0.0))) || (!(u.truth(u.path(this, &["rangeStrip", "visible"])?)))
        {
            return Ok(Undefined);
        }
        let at = Number(f64::from(u.int(u.send(
            u.get(this, "_rangeRounds")?,
            "indexOf",
            &[u.get(this, "_rangeRound")?],
        )?)));
        let step = Number(f64::from(u.int(
            if u.equals(
                u.get(event, "currentTarget")?,
                u.path(this, &["rangeStrip", "picker", "prevRound"])?,
            ) {
                Number(-1.0)
            } else {
                Number(1.0)
            },
        )));
        u.set(
            this,
            "_rangeRound",
            Number(f64::from(u.int(u.at(
                u.get(this, "_rangeRounds")?,
                Number(
                    (u.number(u.plus(
                        Number((u.number(u.plus(at, step))) % (u.number(count))),
                        count,
                    ))) % (u.number(count)),
                ),
            )?))),
        )?;
        u.send(this, "showRangeStrip", &[])?;
        Ok(Undefined)
    }

    fn sandbox_reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "_sandbox")?.missing() {
            return Ok(Undefined);
        }
        u.send(u.get(this, "_sandbox")?, "reset", &[])?;
        u.send(this, "showSandbox", &[])?;
        u.send(this, "showPlacement", &[])?;
        Ok(Undefined)
    }

    fn get_sandbox(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_sandbox")
    }

    fn on_sandbox_round(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.get(this, "_sandbox")?.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_sandbox")?,
            "stepRound",
            &[
                if u.equals(
                    u.get(event, "currentTarget")?,
                    u.path(this, &["sandboxPanel", "prevRound"])?,
                ) {
                    Number(-1.0)
                } else {
                    Number(1.0)
                },
            ],
        )?;
        u.send(this, "showSandboxPanel", &[])?;
        Ok(Undefined)
    }

    fn on_sandbox_reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "sandboxReset", &[])?;
        Ok(Undefined)
    }

    fn on_sandbox_go(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "sandboxGo", &[])?;
        Ok(Undefined)
    }

    fn show_sandbox_panel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let panel = u.get(this, "sandboxPanel")?;
        if panel.missing() {
            return Ok(Undefined);
        }
        if u.get(this, "_sandbox")?.missing() {
            u.set(panel, "visible", Flag(false))?;
            return Ok(Undefined);
        }
        let can_go = Flag(u.truth(
            if u.truth(u.get(u.class("survarium.range.DeskMode")?, "on")?) {
                Flag(!u.equals(u.path(this, &["_sandbox", "round"])?, Number(0.0)))
            } else {
                u.send(u.class("survarium.range.RangeLaunch")?, "canGo", &[])?
            },
        ));
        u.send(
            panel,
            "show",
            &[
                u.path(this, &["_sandbox", "round"])?,
                u.path(this, &["_sandbox", "rounds", "length"])?,
                can_go,
                u.get(u.class("survarium.range.DeskMode")?, "on")?,
            ],
        )?;
        u.set(u.get(this, "deskTake")?, "enabled", can_go)?;
        let room = Number(u.number(u.plus(u.path(this, &["container", "x"])?, u.get(this, "x")?)));
        u.set(
            panel,
            "scaleX",
            u.set(
                panel,
                "scaleY",
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        Number(1.0),
                        Number(
                            (u.number(u.send(
                                u.class("Math")?,
                                "max",
                                &[Number(1.0), Number((u.number(room)) - (48.0))],
                            )?)) / (u.number(
                                u.get(u.class("survarium.upgrade.SandboxPanel")?, "WIDTH")?,
                            )),
                        ),
                    ],
                )?,
            )?,
        )?;
        u.set(
            panel,
            "x",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (((u.number(room))
                        - ((u.number(
                            u.get(u.class("survarium.upgrade.SandboxPanel")?, "WIDTH")?,
                        )) * (u.number(u.get(panel, "scaleX")?))))
                        / (2.0))
                        - (u.number(u.get(this, "x")?)),
                )],
            )?,
        )?;
        let bottom = Number(
            u.number(if u.truth(u.path(this, &["placement", "visible"])?) {
                Number((u.number(u.path(this, &["placement", "y"])?)) - (8.0))
            } else {
                Number(
                    ((u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                        - (u.number(u.get(this, "y")?)))
                        - (96.0),
                )
            }),
        );
        u.set(
            panel,
            "y",
            u.send(
                u.class("Math")?,
                "round",
                &[Number(
                    (u.number(bottom))
                        - ((u
                            .number(u.get(u.class("survarium.upgrade.SandboxPanel")?, "HEIGHT")?))
                            * (u.number(u.get(panel, "scaleY")?))),
                )],
            )?,
        )?;
        Ok(Undefined)
    }

    fn show_nothing_fits(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let format: Value;
        if u.get(this, "_nothingFits")?.missing() {
            return Ok(Undefined);
        }
        u.set(u.get(this, "_nothingFits")?, "visible", {
            let test = Flag(!u.get(this, "_sandbox")?.missing());
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(u.path(this, &["_attachmentSlots", "length"])?, Number(0.0)))
            }
        })?;
        if u.truth(u.path(this, &["_nothingFits", "visible"])?) {
            format = u.construct(
                u.class("TextFormat")?,
                &[
                    u.text("Calibri"),
                    Number(18.0),
                    Number(11845831.0),
                    Flag(true),
                ],
            )?;
            u.set(format, "align", u.text("center"))?;
            u.set(u.get(this, "_nothingFits")?, "defaultTextFormat", format)?;
            u.set(
                u.get(this, "_nothingFits")?,
                "text",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("st_srp_range_nothing_fits")],
                )?,
            )?;
        }
        Ok(Undefined)
    }

    fn complete_relocate(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let result = Value::arg(args, 0);

        let drag_event = u.get(result, "dragEvent")?;
        let slot = u.cast(
            u.get(drag_event, "target")?,
            u.class("survarium.upgrade.UpgradeSlot")?,
        );
        u.send(
            slot,
            "setData",
            &[u.send(
                this,
                "create_item",
                &[u.path(drag_event, &["dragData", "itemId"])?],
            )?],
        )?;
        Ok(Undefined)
    }

    fn accept_changes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_hasChanges", Flag(false))?;
        u.send(this, "closePopup", &[])?;
        Ok(Undefined)
    }

    fn cancel_changes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;

        let drops = u.list(&[]);
        let puts = u.list(&[]);
        let mut parts = u.list(&[]);
        u.set(this, "_hasChanges", Flag(false))?;
        u.send(this, "closePopup", &[])?;
        {
            let iteration_values = u.get(this, "_slots")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                if (u.truth(u.get(slot, "data")?))
                    && ((!(u.truth(u.get(slot, "startData")?)))
                        || (!u.equals(
                            u.path(slot, &["data", "itemId"])?,
                            u.path(slot, &["startData", "itemId"])?,
                        )))
                {
                    u.send(
                        if u.compare(
                            u.get(slot, "index")?,
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PART_FIRST")?,
                            Comparison::GreaterEqual,
                        ) {
                            parts
                        } else {
                            drops
                        },
                        "push",
                        &[slot],
                    )?;
                }
            }
        }
        {
            let iteration_values = u.send(drops, "concat", &[parts])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "itemCall",
                    &[
                        u.text("drop_upgrade_item"),
                        u.path(this, &["_data", "itemId"])?,
                        Number(f64::from(u.int(u.path(slot, &["data", "itemId"])?) as u32)),
                    ],
                )?;
            }
        }
        parts = u.list(&[]);
        {
            let iteration_values = u.get(this, "_slots")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                if (u.truth(u.get(slot, "startData")?))
                    && ((!(u.truth(u.get(slot, "data")?)))
                        || (!u.equals(
                            u.path(slot, &["data", "itemId"])?,
                            u.path(slot, &["startData", "itemId"])?,
                        )))
                {
                    u.send(
                        if u.compare(
                            u.get(slot, "index")?,
                            u.get(u.class("survarium.upgrade.UpgradeWindow")?, "PART_FIRST")?,
                            Comparison::GreaterEqual,
                        ) {
                            parts
                        } else {
                            puts
                        },
                        "push",
                        &[slot],
                    )?;
                }
            }
        }
        {
            let iteration_values = u.send(parts, "concat", &[puts])?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                slot = u.at(iteration_values, key_of)?;
                u.send(
                    u.class("survarium.player.LocalPlayerProfile")?,
                    "itemCall",
                    &[
                        u.text("relocate_upgrade_item"),
                        u.path(this, &["_data", "itemId"])?,
                        Number(f64::from(
                            u.int(u.path(slot, &["startData", "itemId"])?) as u32
                        )),
                        Number(f64::from(u.int(u.get(slot, "index")?) as u32)),
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_itemsAgreements",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(
            this,
            "attachmentPairs",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(
            this,
            "ownCamouflages",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(this, "skinHosts", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(
            this,
            "stockScopes",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(this, "hostDictId", Number(-1.0))?;
        u.set(this, "textSizes", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "PART_FIRST", Number(7.0))?;
        u.set(this, "PART_LAST", Number(13.0))?;
        u.set(this, "PAIRED_MAG", Number(2682.0))?;
        u.set(this, "SHOW_CARD", u.text("upgradeShowCard"))?;
        u.set(this, "HIDE_CARD", u.text("upgradeHideCard"))?;
        u.set(this, "PAGE_APPEARANCE", Number(1.0))?;
        u.set(this, "TITLE_WIDTH", Number(176.0))?;
        u.set(this, "TITLE_WIDTH_BETWEEN_ARROWS", Number(124.0))?;
        u.set(this, "PAGE_PREV_X", Number(7.0))?;
        u.set(this, "PAGE_NEXT_X", Number(162.0))?;
        u.set(this, "PAGE_ARROW_Y", Number(6.5))?;
        u.set(this, "SEPARATOR_Y", Number(352.0))?;
        u.set(this, "SEPARATOR_MAX_HEIGHT", Number(5.0))?;
        u.set(this, "WEAPON_DECALS", Number(2.0))?;
        u.set(this, "HELMET_DECALS", Number(1.0))?;
        u.set(this, "DESK_BUTTON_ROW", Number(38.0))?;
        u.set(this, "ROWS", Number(4.0))?;
        u.set(this, "ROW_STEPS", Number(20.0))?;
        u.set(this, "NEXT_SLOT", Number(11.0))?;
        u.set(this, "ATTACHMENTS_BOTTOM", Number(521.0))?;
        u.set(this, "ATTACHMENTS_MIN_GAP", Number(6.0))?;
        u.set(this, "SQUARE_LEFT", Number(-16.5))?;
        u.set(this, "SQUARE_TOP", Number(4.0))?;
        u.set(this, "SQUARE_SIZE", Number(107.0))?;
        u.set(this, "LABEL_BOTTOM", Number(136.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "previewHint",
            u.construct(u.class("survarium.upgrade.PreviewHint")?, &[])?,
        )?;
        u.set(this, "partSlots", u.list(&[]))?;
        u.set(
            this,
            "_slotAgreements",
            u.record(&[
                ("3", u.list(&[Number(25.0)])),
                ("0", u.list(&[Number(26.0)])),
                ("1", u.list(&[Number(26.0)])),
                ("2", u.list(&[Number(26.0)])),
            ]),
        )?;
        u.set(this, "_slots", u.construct(u.class("Array")?, &[])?)?;
        u.set(
            this,
            "_page",
            u.get(
                u.class("survarium.upgrade.UpgradeWindow")?,
                "PAGE_ATTACHMENTS",
            )?,
        )?;
        u.set(this, "_attachmentSlots", u.list(&[]))?;
        u.set(this, "_openOn", Number(-1.0))?;
        u.set(this, "_footerYs", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "_rowLayer", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "_rowMask", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(this, "_attachmentsExtra", Number(0.0))?;
        u.set(this, "_buying", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(this, "_side", Number(0.0))?;
        u.set(this, "_rangeRounds", u.list(&[]))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}
