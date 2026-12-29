use super::*;

pub mod constrained_element {
    use super::*;
    pub const CONSTRAINED_ELEMENT: Panel = Panel {
        name: "scaleform.clik.utils.ConstrainedElement",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("clip", Kind::Reference),
            Field("edges", Kind::Uint),
            Field("left", Kind::Number),
            Field("top", Kind::Number),
            Field("right", Kind::Number),
            Field("bottom", Kind::Number),
            Field("scaleX", Kind::Number),
            Field("scaleY", Kind::Number),
            Method("toString", to_string),
        ],
        start: None,
        create: Some(build),
    };

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[ConstrainedElement "),
                u.get(this, "clip")?,
                u.text(", edges="),
                u.get(this, "edges")?,
                u.text(", left="),
                u.get(this, "left")?,
                u.text(", right="),
                u.get(this, "right")?,
                u.text(", top="),
                u.get(this, "top")?,
                u.text(", bottom="),
                u.get(this, "bottom")?,
                u.text(", scaleX="),
                u.get(this, "scaleX")?,
                u.text(", scaleY="),
                u.get(this, "scaleY")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let clip = Value::arg(args, 0);
        let edges = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let left = Number(u.number(Value::arg(args, 2)));
        let top = Number(u.number(Value::arg(args, 3)));
        let right = Number(u.number(Value::arg(args, 4)));
        let bottom = Number(u.number(Value::arg(args, 5)));
        let scale_x = Number(u.number(Value::arg(args, 6)));
        let scale_y = Number(u.number(Value::arg(args, 7)));
        u.base_init(this, "Object", &[])?;
        u.set(this, "clip", clip)?;
        u.set(this, "edges", edges)?;
        u.set(this, "left", left)?;
        u.set(this, "top", top)?;
        u.set(this, "right", right)?;
        u.set(this, "bottom", bottom)?;
        u.set(this, "scaleX", scale_x)?;
        u.set(this, "scaleY", scale_y)?;
        Ok(Undefined)
    }
}

pub mod constraints {
    use super::*;
    pub const CONSTRAINTS: Panel = Panel {
        name: "scaleform.clik.utils.Constraints",
        base: "EventDispatcher",
        interfaces: &[],
        shared: &[
            Field("LEFT", Kind::Uint),
            Field("RIGHT", Kind::Uint),
            Field("TOP", Kind::Uint),
            Field("BOTTOM", Kind::Uint),
            Field("ALL", Kind::Uint),
            Field("CENTER_H", Kind::Uint),
            Field("CENTER_V", Kind::Uint),
        ],
        instance: &[
            Field("scope", Kind::Reference),
            Field("scaleMode", Kind::String),
            Field("parentXAdjust", Kind::Number),
            Field("parentYAdjust", Kind::Number),
            Field("elements", Kind::Reference),
            Field("elementCount", Kind::Int),
            Field("parentConstraints", Kind::Reference),
            Field("lastWidth", Kind::Number),
            Field("lastHeight", Kind::Number),
            Method("addElement", add_element),
            Method("removeElement", remove_element),
            Method("removeAllElements", remove_all_elements),
            Method("getElement", get_element),
            Method("updateElement", update_element),
            Method("getXAdjust", get_x_adjust),
            Method("getYAdjust", get_y_adjust),
            Method("update", update),
            Method("toString", to_string),
            Method("handleScopeAddedToStage", handle_scope_added_to_stage),
            Method("addToParentConstraints", add_to_parent_constraints),
            Method(
                "handleParentConstraintsResize",
                handle_parent_constraints_resize,
            ),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn add_element(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let clip = Value::arg(args, 1);
        let edges = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        if clip.missing() {
            return Ok(Undefined);
        }
        let mut w = Number(u.number(u.path(this, &["scope", "width"])?));
        let mut h = Number(u.number(u.path(this, &["scope", "height"])?));
        if (!u.path(this, &["scope", "parent"])?.missing())
            && (u.is(u.path(this, &["scope", "parent"])?, u.class("Stage")?))
        {
            w = Number(u.number(u.path(this, &["scope", "stage", "stageWidth"])?));
            h = Number(u.number(u.path(this, &["scope", "stage", "stageHeight"])?));
        }
        let element = u.construct(
            u.class("scaleform.clik.utils.ConstrainedElement")?,
            &[
                clip,
                edges,
                u.get(clip, "x")?,
                u.get(clip, "y")?,
                Number(
                    ((u.number(w)) / (u.number(u.path(this, &["scope", "scaleX"])?)))
                        - (u.number(u.plus(u.get(clip, "x")?, u.get(clip, "width")?))),
                ),
                Number(
                    ((u.number(h)) / (u.number(u.path(this, &["scope", "scaleY"])?)))
                        - (u.number(u.plus(u.get(clip, "y")?, u.get(clip, "height")?))),
                ),
                u.get(clip, "scaleX")?,
                u.get(clip, "scaleY")?,
            ],
        )?;
        if u.at(u.get(this, "elements")?, name)?.missing() {
            u.set(
                this,
                "elementCount",
                Number((u.number(u.get(this, "elementCount")?)) + 1.0),
            )?;
        }
        u.put(u.get(this, "elements")?, name, element)?;
        Ok(Undefined)
    }

    fn remove_element(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        if !u.at(u.get(this, "elements")?, name)?.missing() {
            u.set(
                this,
                "elementCount",
                Number((u.number(u.get(this, "elementCount")?)) - 1.0),
            )?;
        }
        u.remove(u.get(this, "elements")?, name)?;
        Ok(Undefined)
    }

    fn remove_all_elements(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut name: Value;
        {
            let iteration_values = u.get(this, "elements")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                name = u.coerce(key_of, Kind::String);
                if u.is(
                    u.at(u.get(this, "elements")?, name)?,
                    u.class("scaleform.clik.utils.ConstrainedElement")?,
                ) {
                    u.set(
                        this,
                        "elementCount",
                        Number((u.number(u.get(this, "elementCount")?)) - 1.0),
                    )?;
                    u.remove(u.get(this, "elements")?, name)?;
                }
            }
        }
        Ok(Undefined)
    }

    fn get_element(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(u.cast(
            u.at(u.get(this, "elements")?, name)?,
            u.class("scaleform.clik.utils.ConstrainedElement")?,
        ))
    }

    fn update_element(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let clip = Value::arg(args, 1);

        if clip.missing() {
            return Ok(Undefined);
        }
        let element = u.cast(
            u.at(u.get(this, "elements")?, name)?,
            u.class("scaleform.clik.utils.ConstrainedElement")?,
        );
        if element.missing() {
            return Ok(Undefined);
        }
        u.set(element, "clip", clip)?;
        Ok(Undefined)
    }

    fn get_x_adjust(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.get(this, "scaleMode")?, u.text("reflow")) {
            return Ok(Number(u.number(u.get(this, "parentXAdjust")?)));
        }
        Ok(Number(
            (u.number(u.get(this, "parentXAdjust")?))
                / (u.number(u.path(this, &["scope", "scaleX"])?)),
        ))
    }

    fn get_y_adjust(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.get(this, "scaleMode")?, u.text("reflow")) {
            return Ok(Number(u.number(u.get(this, "parentYAdjust")?)));
        }
        Ok(Number(
            (u.number(u.get(this, "parentYAdjust")?))
                / (u.number(u.path(this, &["scope", "scaleY"])?)),
        ))
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let width = Number(u.number(Value::arg(args, 0)));
        let height = Number(u.number(Value::arg(args, 1)));

        let mut n: Value;
        let mut element: Value;
        let mut edges: Value;
        let mut clip: Value;
        let mut nw: Value;
        let mut nh: Value;
        u.set(this, "lastWidth", width)?;
        u.set(this, "lastHeight", height)?;
        if u.equals(u.get(this, "elementCount")?, Number(0.0)) {
            return Ok(Undefined);
        }
        let x_adjust = Number(u.number(u.send(this, "getXAdjust", &[])?));
        let y_adjust = Number(u.number(u.send(this, "getYAdjust", &[])?));
        let counter_scale = Flag(u.equals(u.get(this, "scaleMode")?, u.text("counterScale")));
        {
            let iteration_values = u.get(this, "elements")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                n = u.coerce(key_of, Kind::String);
                element = u.cast(
                    u.at(u.get(this, "elements")?, n)?,
                    u.class("scaleform.clik.utils.ConstrainedElement")?,
                );
                edges = Number(f64::from(u.int(u.get(element, "edges")?) as u32));
                clip = u.get(element, "clip")?;
                if u.truth(counter_scale) {
                    u.set(
                        clip,
                        "scaleX",
                        Number((u.number(u.get(element, "scaleX")?)) * (u.number(x_adjust))),
                    )?;
                    u.set(
                        clip,
                        "scaleY",
                        Number((u.number(u.get(element, "scaleY")?)) * (u.number(y_adjust))),
                    )?;
                    if u.equals(
                        Number(f64::from(
                            u.int(edges)
                                & u.int(u.get(
                                    u.class("scaleform.clik.utils.Constraints")?,
                                    "CENTER_H",
                                )?),
                        )),
                        Number(0.0),
                    ) {
                        if u.compare(
                            Number(f64::from(
                                u.int(edges)
                                    & u.int(u.get(
                                        u.class("scaleform.clik.utils.Constraints")?,
                                        "LEFT",
                                    )?),
                            )),
                            Number(0.0),
                            Comparison::Greater,
                        ) {
                            u.set(
                                clip,
                                "x",
                                Number((u.number(u.get(element, "left")?)) * (u.number(x_adjust))),
                            )?;
                            if u.compare(
                                Number(f64::from(
                                    u.int(edges)
                                        & u.int(u.get(
                                            u.class("scaleform.clik.utils.Constraints")?,
                                            "RIGHT",
                                        )?),
                                )),
                                Number(0.0),
                                Comparison::Greater,
                            ) {
                                nw = Number(
                                    ((u.number(width)) - (u.number(u.get(element, "left")?)))
                                        - (u.number(u.get(element, "right")?)),
                                );
                                if !(u.is(clip, u.class("TextField")?)) {
                                    nw = Number((u.number(nw)) * (u.number(x_adjust)));
                                }
                                u.set(clip, "width", nw)?;
                            }
                        } else if u.compare(
                            Number(f64::from(
                                u.int(edges)
                                    & u.int(u.get(
                                        u.class("scaleform.clik.utils.Constraints")?,
                                        "RIGHT",
                                    )?),
                            )),
                            Number(0.0),
                            Comparison::Greater,
                        ) {
                            u.set(
                                clip,
                                "x",
                                Number(
                                    (((u.number(width)) - (u.number(u.get(element, "right")?)))
                                        * (u.number(x_adjust)))
                                        - (u.number(u.get(clip, "width")?)),
                                ),
                            )?;
                        }
                    }
                    if u.equals(
                        Number(f64::from(
                            u.int(edges)
                                & u.int(u.get(
                                    u.class("scaleform.clik.utils.Constraints")?,
                                    "CENTER_V",
                                )?),
                        )),
                        Number(0.0),
                    ) {
                        if u.compare(
                            Number(f64::from(
                                u.int(edges)
                                    & u.int(u.get(
                                        u.class("scaleform.clik.utils.Constraints")?,
                                        "TOP",
                                    )?),
                            )),
                            Number(0.0),
                            Comparison::Greater,
                        ) {
                            u.set(
                                clip,
                                "y",
                                Number((u.number(u.get(element, "top")?)) * (u.number(y_adjust))),
                            )?;
                            if u.compare(
                                Number(f64::from(
                                    u.int(edges)
                                        & u.int(u.get(
                                            u.class("scaleform.clik.utils.Constraints")?,
                                            "BOTTOM",
                                        )?),
                                )),
                                Number(0.0),
                                Comparison::Greater,
                            ) {
                                nh = Number(
                                    ((u.number(height)) - (u.number(u.get(element, "top")?)))
                                        - (u.number(u.get(element, "bottom")?)),
                                );
                                if !(u.is(clip, u.class("TextField")?)) {
                                    nh = Number((u.number(nh)) * (u.number(y_adjust)));
                                }
                                u.set(clip, "height", nh)?;
                            }
                        } else if u.compare(
                            Number(f64::from(
                                u.int(edges)
                                    & u.int(u.get(
                                        u.class("scaleform.clik.utils.Constraints")?,
                                        "BOTTOM",
                                    )?),
                            )),
                            Number(0.0),
                            Comparison::Greater,
                        ) {
                            u.set(
                                clip,
                                "y",
                                Number(
                                    (((u.number(height)) - (u.number(u.get(element, "bottom")?)))
                                        * (u.number(y_adjust)))
                                        - (u.number(u.get(clip, "height")?)),
                                ),
                            )?;
                        }
                    }
                } else {
                    if (u.equals(
                        Number(f64::from(
                            u.int(edges)
                                & u.int(u.get(
                                    u.class("scaleform.clik.utils.Constraints")?,
                                    "CENTER_H",
                                )?),
                        )),
                        Number(0.0),
                    )) && (u.compare(
                        Number(f64::from(
                            u.int(edges)
                                & u.int(
                                    u.get(u.class("scaleform.clik.utils.Constraints")?, "RIGHT")?,
                                ),
                        )),
                        Number(0.0),
                        Comparison::Greater,
                    )) {
                        if u.compare(
                            Number(f64::from(
                                u.int(edges)
                                    & u.int(u.get(
                                        u.class("scaleform.clik.utils.Constraints")?,
                                        "LEFT",
                                    )?),
                            )),
                            Number(0.0),
                            Comparison::Greater,
                        ) {
                            u.set(
                                clip,
                                "width",
                                Number(
                                    ((u.number(width)) - (u.number(u.get(element, "left")?)))
                                        - (u.number(u.get(element, "right")?)),
                                ),
                            )?;
                        } else {
                            u.set(
                                clip,
                                "x",
                                Number(
                                    ((u.number(width)) - (u.number(u.get(clip, "width")?)))
                                        - (u.number(u.get(element, "right")?)),
                                ),
                            )?;
                        }
                    }
                    if (u.equals(
                        Number(f64::from(
                            u.int(edges)
                                & u.int(u.get(
                                    u.class("scaleform.clik.utils.Constraints")?,
                                    "CENTER_V",
                                )?),
                        )),
                        Number(0.0),
                    )) && (u.compare(
                        Number(f64::from(
                            u.int(edges)
                                & u.int(
                                    u.get(u.class("scaleform.clik.utils.Constraints")?, "BOTTOM")?,
                                ),
                        )),
                        Number(0.0),
                        Comparison::Greater,
                    )) {
                        if u.compare(
                            Number(f64::from(
                                u.int(edges)
                                    & u.int(u.get(
                                        u.class("scaleform.clik.utils.Constraints")?,
                                        "TOP",
                                    )?),
                            )),
                            Number(0.0),
                            Comparison::Greater,
                        ) {
                            u.set(
                                clip,
                                "height",
                                Number(
                                    ((u.number(height)) - (u.number(u.get(element, "top")?)))
                                        - (u.number(u.get(element, "bottom")?)),
                                ),
                            )?;
                        } else {
                            u.set(
                                clip,
                                "y",
                                Number(
                                    ((u.number(height)) - (u.number(u.get(clip, "height")?)))
                                        - (u.number(u.get(element, "bottom")?)),
                                ),
                            )?;
                        }
                    }
                    if u.is(clip, u.class("scaleform.clik.core.UIComponent")?) {
                        u.send(
                            u.cast(clip, u.class("scaleform.clik.core.UIComponent")?),
                            "validateNow",
                            &[],
                        )?;
                    }
                }
                if u.compare(
                    Number(f64::from(
                        u.int(edges)
                            & u.int(
                                u.get(u.class("scaleform.clik.utils.Constraints")?, "CENTER_H")?,
                            ),
                    )),
                    Number(0.0),
                    Comparison::Greater,
                ) {
                    u.set(
                        clip,
                        "x",
                        Number(
                            (((u.number(width)) * (0.5)) * (u.number(x_adjust)))
                                - ((u.number(u.get(clip, "width")?)) * (0.5)),
                        ),
                    )?;
                }
                if u.compare(
                    Number(f64::from(
                        u.int(edges)
                            & u.int(
                                u.get(u.class("scaleform.clik.utils.Constraints")?, "CENTER_V")?,
                            ),
                    )),
                    Number(0.0),
                    Comparison::Greater,
                ) {
                    u.set(
                        clip,
                        "y",
                        Number(
                            (((u.number(height)) * (0.5)) * (u.number(y_adjust)))
                                - ((u.number(u.get(clip, "height")?)) * (0.5)),
                        ),
                    )?;
                }
            }
        }
        if !(u.truth(counter_scale)) {
            u.set(
                u.get(this, "scope")?,
                "scaleX",
                u.get(this, "parentXAdjust")?,
            )?;
            u.set(
                u.get(this, "scope")?,
                "scaleY",
                u.get(this, "parentYAdjust")?,
            )?;
        }
        if u.truth(u.send(this, "hasEventListener", &[u.text("resize")])?) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("scaleform.clik.events.ResizeEvent")?,
                    &[u.text("resize"), x_adjust, y_adjust],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut n: Value;
        let l = Number(f64::from(
            u.int(u.path(this, &["elements", "length"])?) as u32
        ));
        let mut str = u.coerce(
            u.add(&[u.text("[CLIK Constraints ("), l, u.text(")]")]),
            Kind::String,
        );
        {
            let iteration_values = u.get(this, "elements")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                n = u.coerce(key_of, Kind::String);
                str = u.coerce(
                    u.plus(
                        str,
                        u.add(&[
                            u.text("\x0a\x09"),
                            n,
                            u.text(": "),
                            u.send(u.at(u.get(this, "elements")?, n)?, "toString", &[])?,
                        ]),
                    ),
                    Kind::String,
                );
            }
        }
        Ok(u.coerce(str, Kind::String))
    }

    fn handle_scope_added_to_stage(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "addToParentConstraints", &[])?;
        Ok(Undefined)
    }

    fn add_to_parent_constraints(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "parentConstraints")?.missing() {
            u.send(
                u.get(this, "parentConstraints")?,
                "removeEventListener",
                &[
                    u.text("resize"),
                    u.get(this, "handleParentConstraintsResize")?,
                ],
            )?;
        }
        u.set(this, "parentConstraints", Null)?;
        let mut p = u.path(this, &["scope", "parent"])?;
        if p.missing() {
            return Ok(Undefined);
        }

        while !p.missing() {
            u.iteration()?;
            if u.truth(u.send(p, "hasOwnProperty", &[u.text("constraints")])?) {
                u.set(
                    this,
                    "parentConstraints",
                    u.cast(
                        u.at(p, u.text("constraints"))?,
                        u.class("scaleform.clik.utils.Constraints")?,
                    ),
                )?;
                if (!u.get(this, "parentConstraints")?.missing())
                    && (u.equals(
                        u.path(this, &["parentConstraints", "scaleMode"])?,
                        u.text("reflow"),
                    ))
                {
                    return Ok(Undefined);
                }
                if (!u.get(this, "parentConstraints")?.missing())
                    && (u.equals(u.get(this, "scaleMode")?, u.text("reflow")))
                {
                    return Ok(Undefined);
                }
                if !u.get(this, "parentConstraints")?.missing() {
                    u.send(
                        u.get(this, "parentConstraints")?,
                        "addEventListener",
                        &[
                            u.text("resize"),
                            u.get(this, "handleParentConstraintsResize")?,
                            Flag(false),
                            Number(0.0),
                            Flag(true),
                        ],
                    )?;
                    break;
                }
            }
            p = u.get(p, "parent")?;
        }
        if !u.get(this, "parentConstraints")?.missing() {
            u.set(
                this,
                "parentXAdjust",
                u.send(u.get(this, "parentConstraints")?, "getXAdjust", &[])?,
            )?;
            u.set(
                this,
                "parentYAdjust",
                u.send(u.get(this, "parentConstraints")?, "getYAdjust", &[])?,
            )?;
        }
        Ok(Undefined)
    }

    fn handle_parent_constraints_resize(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.set(this, "parentXAdjust", u.get(event, "scaleX")?)?;
        u.set(this, "parentYAdjust", u.get(event, "scaleY")?)?;
        u.send(
            this,
            "update",
            &[u.get(this, "lastWidth")?, u.get(this, "lastHeight")?],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "LEFT", Number(1.0))?;
        u.set(this, "RIGHT", Number(2.0))?;
        u.set(this, "TOP", Number(4.0))?;
        u.set(this, "BOTTOM", Number(8.0))?;
        u.set(
            this,
            "ALL",
            Number(f64::from(
                u.int(Number(f64::from(
                    u.int(Number(f64::from(
                        u.int(u.get(this, "LEFT")?) | u.int(u.get(this, "RIGHT")?),
                    ))) | u.int(u.get(this, "TOP")?),
                ))) | u.int(u.get(this, "BOTTOM")?),
            )),
        )?;
        u.set(this, "CENTER_H", Number(16.0))?;
        u.set(this, "CENTER_V", Number(32.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope_value = Value::arg(args, 0);
        let scale_mode_value = u.coerce(
            args.get(1).copied().unwrap_or(u.text("counterScale")),
            Kind::String,
        );
        u.set(this, "scaleMode", u.text("counterScale"))?;
        u.set(this, "parentXAdjust", Number(1.0))?;
        u.set(this, "parentYAdjust", Number(1.0))?;
        u.base_init(this, "EventDispatcher", &[])?;
        u.set(this, "scope", scope_value)?;
        u.set(this, "scaleMode", scale_mode_value)?;
        u.set(this, "elements", u.record(&[]))?;
        u.set(this, "lastWidth", u.get(scope_value, "width")?)?;
        u.set(this, "lastHeight", u.get(scope_value, "height")?)?;
        u.send(
            scope_value,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "handleScopeAddedToStage")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            scope_value,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "handleScopeAddedToStage")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod padding {
    use super::*;
    pub const PADDING: Panel = Panel {
        name: "scaleform.clik.utils.Padding",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("top", Kind::Number),
            Field("bottom", Kind::Number),
            Field("left", Kind::Number),
            Field("right", Kind::Number),
            Read("vertical", get_vertical),
            Read("horizontal", get_horizontal),
            Method("toString", to_string),
        ],
        start: None,
        create: Some(build),
    };

    fn get_vertical(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            u.plus(u.get(this, "top")?, u.get(this, "bottom")?),
        )))
    }

    fn get_horizontal(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(
            u.plus(u.get(this, "left")?, u.get(this, "right")?),
        )))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[Padding top="),
                u.get(this, "top")?,
                u.text(" bottom="),
                u.get(this, "bottom")?,
                u.text(" left="),
                u.get(this, "left")?,
                u.text(" right="),
                u.get(this, "right")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rest = u.list(args.get(0..).unwrap_or_default());
        u.set(this, "top", Number(0.0))?;
        u.set(this, "bottom", Number(0.0))?;
        u.set(this, "left", Number(0.0))?;
        u.set(this, "right", Number(0.0))?;
        u.base_init(this, "Object", &[])?;
        'choice1: {
            let case_value = u.get(rest, "length")?;
            let choice = if case_value == Number(0.0) {
                0
            } else if case_value == Number(1.0) {
                1
            } else if case_value == Number(2.0) {
                2
            } else if case_value == Number(4.0) {
                3
            } else {
                4
            };
            if choice == 0 {
                break 'choice1;
            }
            if choice <= 1 {
                u.set(
                    this,
                    "top",
                    u.set(
                        this,
                        "right",
                        u.set(
                            this,
                            "bottom",
                            u.set(this, "left", Number(u.number(u.at(rest, Number(0.0))?)))?,
                        )?,
                    )?,
                )?;
                break 'choice1;
            }
            if choice <= 2 {
                u.set(
                    this,
                    "top",
                    u.set(this, "bottom", Number(u.number(u.at(rest, Number(0.0))?)))?,
                )?;
                u.set(
                    this,
                    "right",
                    u.set(this, "left", Number(u.number(u.at(rest, Number(1.0))?)))?,
                )?;
                break 'choice1;
            }
            if choice <= 3 {
                u.set(this, "top", Number(u.number(u.at(rest, Number(0.0))?)))?;
                u.set(this, "right", Number(u.number(u.at(rest, Number(1.0))?)))?;
                u.set(this, "bottom", Number(u.number(u.at(rest, Number(2.0))?)))?;
                u.set(this, "left", Number(u.number(u.at(rest, Number(3.0))?)))?;
                break 'choice1;
            }
            if choice <= 4 {
                return Err(Fault::Rejected);
            }
        }
        Ok(Undefined)
    }
}

pub mod weak_ref_dictionary {
    use super::*;
    pub const WEAK_REF_DICTIONARY: Panel = Panel {
        name: "scaleform.clik.utils.WeakRefDictionary",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_dictionary", Kind::Reference),
            Method("setValue", set_value),
            Method("getValue", get_value),
        ],
        start: None,
        create: Some(build),
    };

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = Value::arg(args, 0);
        let value = Value::arg(args, 1);
        let mut dvalue: Value;
        let mut dkey: Value;

        {
            let iteration_values = u.get(this, "_dictionary")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                dvalue = key_of;
                dkey = u.at(u.get(this, "_dictionary")?, dvalue)?;
                if u.equals(key, dkey) {
                    u.remove(u.get(this, "_dictionary")?, dvalue)?;
                }
            }
        }
        u.put(u.get(this, "_dictionary")?, value, key)?;
        Ok(Undefined)
    }

    fn get_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let key = Value::arg(args, 0);
        let mut dvalue: Value;
        let mut dkey: Value;

        {
            let iteration_values = u.get(this, "_dictionary")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                dvalue = key_of;
                dkey = u.at(u.get(this, "_dictionary")?, dvalue)?;
                if u.equals(key, dkey) {
                    return Ok(dvalue);
                }
            }
        }
        Ok(Null)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Object", &[])?;
        u.set(
            this,
            "_dictionary",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        Ok(Undefined)
    }
}
