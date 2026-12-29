use super::*;

pub mod item_drag_slot {
    use super::*;
    pub const ITEM_DRAG_SLOT: Panel = Panel {
        name: "survarium.paperdoll.ItemDragSlot",
        base: "survarium.controls.ListDragSlot",
        interfaces: &["survarium.interfaces.IPaperDollSlot"],
        shared: &[
            Field("KEY_CLICK", Kind::String),
            Field("KEY_SIZE", Kind::Int),
            Field("KEY_PAD", Kind::Int),
            Field("KEY_MIN_SIZE", Kind::Int),
        ],
        instance: &[
            Field("itemRenderer", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("_artifact", Kind::Boolean),
            Field("_label", Kind::String),
            Field("_highlighted", Kind::Boolean),
            Field("_isTemponary", Kind::Boolean),
            Field("statesEmpty", Kind::String),
            Field("_realData", Kind::Reference),
            Field("_rendererY", Kind::Int),
            Field("_drawMultilineType", Kind::Boolean),
            Field("statesHighlighted", Kind::String),
            Field("statesHighlightedEmpty", Kind::String),
            Field("_look", Kind::String),
            Write("label", set_label),
            Read("label", get_label),
            Field("_keyRoom", Kind::Number),
            Field("_keyBadge", Kind::Reference),
            Field("_keyText", Kind::Reference),
            Field("_keyLabel", Kind::String),
            Write("keyLabel", set_key_label),
            Method("onKeyDown", on_key_down),
            Method("onKeyClick", on_key_click),
            Read("keyBadge", get_key_badge),
            Read("artifact", get_artifact),
            Write("artifact", set_artifact),
            Read("highlighted", get_highlighted),
            Write("highlighted", set_highlighted),
            Read("data", get_data),
            Write("data", set_data),
            Method("hover", hover),
            Method("hideContent", hide_content),
            Method("drawMultilineType", draw_multiline_type),
            Method("setData", set_data_2),
            Method("reset", reset),
            Method("isTemponary", is_temponary),
            Method("dropSlot", drop_slot),
            Method("handleDragStartEvent", handle_drag_start_event),
            Method("handleDragEndEvent", handle_drag_end_event),
            Method("handleDropEvent", handle_drop_event),
            Method("toString", to_string),
            Method("trace_relocate", trace_relocate),
            Method("handleMouseUp", handle_mouse_up),
            Method("handleMouseDown", handle_mouse_down),
            Method("onResetClick", on_reset_click),
            Method("updateSlot", update_slot),
            Method("updateSlotState", update_slot_state),
            Method("getStatePrefix", get_state_prefix),
            Method("setState", set_state),
            Method("configUI", config_ui),
            Method("draw", draw),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(u.get(this, "_label")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_label", value)?;
        u.send(this, "invalidateState", &[])?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_label")?, Kind::String))
    }

    fn set_key_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = u.coerce(Value::arg(args, 0), Kind::String);

        if u.equals(value, u.text("")) {
            value = Null;
        }
        if u.equals(value, u.get(this, "_keyLabel")?) {
            return Ok(Undefined);
        }
        u.set(this, "_keyLabel", value)?;
        if value.missing() {
            if u.truth(u.get(this, "_keyBadge")?) {
                u.set(u.get(this, "_keyBadge")?, "visible", Flag(false))?;
            }
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_keyBadge")?)) {
            u.set(this, "_keyText", u.construct(u.class("TextField")?, &[])?)?;
            u.set(
                u.get(this, "_keyText")?,
                "defaultTextFormat",
                u.construct(
                    u.class("TextFormat")?,
                    &[
                        u.text("Calibri"),
                        u.get(u.class("survarium.paperdoll.ItemDragSlot")?, "KEY_SIZE")?,
                        Number(15132390.0),
                        Flag(true),
                    ],
                )?,
            )?;
            u.set(u.get(this, "_keyText")?, "embedFonts", Flag(true))?;
            u.set(u.get(this, "_keyText")?, "selectable", Flag(false))?;
            u.set(u.get(this, "_keyText")?, "mouseEnabled", Flag(false))?;
            u.set(
                u.get(this, "_keyText")?,
                "autoSize",
                u.get(u.class("TextFieldAutoSize")?, "LEFT")?,
            )?;
            u.set(this, "_keyBadge", u.construct(u.class("Sprite")?, &[])?)?;
            u.set(u.get(this, "_keyBadge")?, "mouseChildren", Flag(false))?;
            u.set(u.get(this, "_keyBadge")?, "buttonMode", Flag(true))?;
            u.send(
                u.get(this, "_keyBadge")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onKeyDown")?,
                ],
            )?;
            u.send(
                u.get(this, "_keyBadge")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onKeyClick")?,
                ],
            )?;
            u.send(
                u.get(this, "_keyBadge")?,
                "addChild",
                &[u.get(this, "_keyText")?],
            )?;
            u.set(
                this,
                "_keyRoom",
                u.get(u.send(this, "getBounds", &[this])?, "width")?,
            )?;
            u.send(this, "addChild", &[u.get(this, "_keyBadge")?])?;
        }
        u.set(u.get(this, "_keyText")?, "text", value)?;
        let format = u.path(this, &["_keyText", "defaultTextFormat"])?;
        let mut size = Number(f64::from(u.int(Number(
            (u.number(u.get(u.class("survarium.paperdoll.ItemDragSlot")?, "KEY_SIZE")?)) - (1.0),
        ))));
        while ((u.compare(u.get(this, "_keyRoom")?, Number(0.0), Comparison::Greater))
            && (u.compare(
                size,
                u.get(u.class("survarium.paperdoll.ItemDragSlot")?, "KEY_MIN_SIZE")?,
                Comparison::GreaterEqual,
            )))
            && (u.compare(
                u.add(&[
                    u.path(this, &["_keyText", "textWidth"])?,
                    Number(
                        (4.0)
                            * (u.number(
                                u.get(u.class("survarium.paperdoll.ItemDragSlot")?, "KEY_PAD")?,
                            )),
                    ),
                    Number(2.0),
                ]),
                u.get(this, "_keyRoom")?,
                Comparison::Greater,
            ))
        {
            u.iteration()?;
            u.set(format, "size", size)?;
            u.send(u.get(this, "_keyText")?, "setTextFormat", &[format])?;
            size = Number(f64::from(u.int(Number((u.number(size)) - 1.0))));
        }
        let w = Number(u.number(u.add(&[
            u.send(
                u.class("Math")?,
                "ceil",
                &[u.path(this, &["_keyText", "textWidth"])?],
            )?,
            Number(
                (2.0) * (u.number(u.get(u.class("survarium.paperdoll.ItemDragSlot")?, "KEY_PAD")?)),
            ),
            Number(2.0),
        ])));
        let h = Number(u.number(u.plus(
            u.send(
                u.class("Math")?,
                "ceil",
                &[u.path(this, &["_keyText", "textHeight"])?],
            )?,
            Number(2.0),
        )));
        u.set(
            u.get(this, "_keyText")?,
            "x",
            Number(
                (u.number(u.get(u.class("survarium.paperdoll.ItemDragSlot")?, "KEY_PAD")?)) - (1.0),
            ),
        )?;
        u.set(u.get(this, "_keyText")?, "y", Number(-1.0))?;
        u.send(u.path(this, &["_keyBadge", "graphics"])?, "clear", &[])?;
        u.send(
            u.path(this, &["_keyBadge", "graphics"])?,
            "beginFill",
            &[Number(0.0), Number(0.6)],
        )?;
        u.send(
            u.path(this, &["_keyBadge", "graphics"])?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.send(u.path(this, &["_keyBadge", "graphics"])?, "endFill", &[])?;
        u.set(
            u.get(this, "_keyBadge")?,
            "x",
            u.set(
                u.get(this, "_keyBadge")?,
                "y",
                u.get(u.class("survarium.paperdoll.ItemDragSlot")?, "KEY_PAD")?,
            )?,
        )?;
        u.set(u.get(this, "_keyBadge")?, "visible", Flag(true))?;
        u.send(this, "addChild", &[u.get(this, "_keyBadge")?])?;
        Ok(Undefined)
    }

    fn on_key_down(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.send(e, "stopPropagation", &[])?;
        Ok(Undefined)
    }

    fn on_key_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.send(e, "stopPropagation", &[])?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[
                    u.get(u.class("survarium.paperdoll.ItemDragSlot")?, "KEY_CLICK")?,
                    Flag(true),
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn get_key_badge(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(
            if (!u.get(this, "_keyBadge")?.missing())
                && (u.truth(u.path(this, &["_keyBadge", "visible"])?))
            {
                u.get(this, "_keyBadge")?
            } else {
                Null
            },
        )
    }

    fn get_artifact(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_artifact")?)))
    }

    fn set_artifact(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_artifact", value)?;
        Ok(Undefined)
    }

    fn get_highlighted(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_highlighted")?)))
    }

    fn set_highlighted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_highlighted", value)?;
        if (u.truth(u.get(this, "enabled")?)) || (u.truth(value)) {
            u.send(this, "setState", &[u.text("out")])?;
        } else {
            u.send(this, "setState", &[u.text("disabled")])?;
        }
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if ((!u.equals(u.get(this, "_data")?, value)) && (u.truth(value)))
            && (u.truth(u.get(this, "selected")?))
        {
            u.set(this, "_data", value)?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "RENDER")?,
                    u.get(this, "onResetClick")?,
                ],
            )?;
        } else {
            u.set(this, "_data", value)?;
        }
        u.set(this, "_look", Null)?;
        u.send(this, "setState", &[u.get(this, "_state")?])?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn hover(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(args.first().copied().unwrap_or(Flag(true))));
        if u.truth(u.get(this, "selected")?) {
            return Ok(Undefined);
        }
        u.send(
            this,
            "setState",
            &[if u.truth(value) {
                u.text("over")
            } else {
                u.text("out")
            }],
        )?;
        Ok(Undefined)
    }

    fn hide_content(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let hide = Flag(u.truth(Value::arg(args, 0)));
        let full = Flag(u.truth(Value::arg(args, 1)));

        _ = Number(u.number(if u.truth(full) {
            Number(0.0)
        } else {
            if u.truth(hide) {
                Number(0.5)
            } else {
                Number(1.0)
            }
        }));
        Ok(Undefined)
    }

    fn draw_multiline_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_drawMultilineType", value)?;
        Ok(Undefined)
    }

    fn set_data_2(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.set(this, "_isTemponary", Flag(false))?;
        u.set(this, "_realData", Null)?;
        u.set(this, "data", data)?;
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "data", u.get(this, "_realData")?)?;
        Ok(Undefined)
    }

    fn is_temponary(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_isTemponary")?)))
    }

    fn drop_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "data")?)) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "_realData",
            u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?),
        )?;
        u.set(this, "data", Null)?;
        u.set(this, "_isTemponary", Flag(true))?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("dropedIn")])?],
        )?;
        Ok(Undefined)
    }

    fn handle_drag_start_event(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "setState", &[u.text("over")])?;
        u.set(this, "data", Null)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("dropedIn")])?],
        )?;
        Ok(Undefined)
    }

    fn handle_drag_end_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        let was_valid_drop = Flag(u.truth(Value::arg(args, 1)));
        u.set(this, "data", u.get(e, "dragData")?)?;
        if ((u.get(e, "dropTarget")?.missing())
            || (u.is(
                u.get(e, "dropTarget")?,
                u.class("survarium.interfaces.IPaperDollSlot")?,
            )))
            || (((!(u.truth(was_valid_drop))) && (!u.get(e, "dropTarget")?.missing()))
                && (!(u.is(
                    u.get(e, "dropTarget")?,
                    u.class("survarium.interfaces.IPaperDollSlot")?,
                ))))
        {
            u.send(this, "dropSlot", &[Flag(false)])?;
        }
        Ok(Undefined)
    }

    fn handle_drop_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if (u.equals(u.get(this, "enabled")?, Flag(false))) || (!(u.truth(u.get(e, "dropTarget")?)))
        {
            return Ok(Flag(false));
        }
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("dropIn")])?],
        )?;
        u.set(
            this,
            "_realData",
            u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?),
        )?;
        u.set(this, "_isTemponary", Flag(true))?;
        u.set(
            this,
            "data",
            u.send(
                u.cast(u.get(e, "dragData")?, u.class("survarium.data.ItemData")?),
                "clone",
                &[],
            )?,
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("dropedIn")])?],
        )?;
        Ok(Flag(true))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[ItemDragSlot "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn trace_relocate(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);

        let mut i = Number(0.0);

        while u.compare(i, u.get(items, "length")?, Comparison::Less) {
            u.iteration()?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn handle_mouse_up(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.send(this, "setState", &[u.text("up")])?;
        u.base_send(
            this,
            "survarium.controls.ListDragSlot",
            "handleMouseUp",
            &[e],
        )?;
        Ok(Undefined)
    }

    fn handle_mouse_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        u.send(this, "setState", &[u.text("down")])?;
        let sf_event = u.cast(e, u.class("scaleform.gfx.MouseEventEx")?);
        _ = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "mouseIdx")?
        }) as u32));
        let btn_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "buttonIdx")?
        }) as u32));
        if ((u.truth(u.send(
            u.class("scaleform.clik.managers.DragManager")?,
            "inDrag",
            &[],
        )?)) || (!(u.truth(u.get(this, "enabled")?))))
            || (!u.equals(btn_idx, Number(0.0)))
        {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "dragEnabled")?) {
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                    u.get(this, "handleMouseUp")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                    u.get(this, "handleMouseMove")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.set(this, "_mouseDownX", u.get(this, "mouseX")?)?;
            u.set(this, "_mouseDownY", u.get(this, "mouseY")?)?;
        }
        Ok(Undefined)
    }

    fn on_reset_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onResetClick")?,
            ],
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("dropIn")])?],
        )?;
        Ok(Undefined)
    }

    fn update_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_data = u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?);
        if u.truth(v_data) {
            u.set(this, "_content", u.get(v_data, "icon")?)?;
            u.set(u.get(this, "contentCanvas")?, "visible", Flag(false))?;
        } else {
            u.set(this, "_content", Null)?;
        }
        if u.truth(u.get(this, "itemRenderer")?) {
            u.set(u.get(this, "itemRenderer")?, "data", v_data)?;
            u.send(u.get(this, "itemRenderer")?, "invalidateData", &[])?;
            u.send(u.get(this, "itemRenderer")?, "validateNow", &[])?;
        }
        Ok(Undefined)
    }

    fn update_slot_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "itemRenderer")?) {
            u.send(
                u.get(this, "itemRenderer")?,
                "updateState",
                &[
                    if (u.truth(u.get(this, "_selected")?))
                        || (u.equals(u.get(this, "_state")?, u.text("over")))
                    {
                        Number(0.0)
                    } else {
                        Number(1.0)
                    },
                ],
            )?;
            u.set(
                u.get(this, "itemRenderer")?,
                "y",
                u.plus(
                    u.get(this, "_rendererY")?,
                    if u.equals(u.get(this, "_state")?, u.text("down")) {
                        Number(1.0)
                    } else {
                        Number(0.0)
                    },
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn get_state_prefix(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(u.coerce(
                if u.truth(u.get(this, "_highlighted")?) {
                    u.get(this, "statesHighlightedEmpty")?
                } else {
                    u.get(this, "statesEmpty")?
                },
                Kind::String,
            ));
        }
        if (u.truth(u.get(this, "_selected")?))
            || ((u.equals(u.get(this, "_state")?, u.text("over")))
                && (u.truth(u.get(this, "_highlighted")?)))
        {
            return Ok(u.text(""));
        }
        Ok(u.coerce(
            if (u.truth(u.get(this, "_highlighted")?)) || (u.truth(u.get(this, "_selected")?)) {
                u.get(this, "statesHighlighted")?
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let state = u.coerce(Value::arg(args, 0), Kind::String);

        let mut this_label: Value;
        let look: Value;
        u.set(this, "_state", state)?;
        let states = u.at(u.get(this, "_stateMap")?, state)?;
        let prefix = u.coerce(u.send(this, "getStatePrefix", &[])?, Kind::String);
        if (states.missing()) || (u.equals(u.get(states, "length")?, Number(0.0))) {
            return Ok(Undefined);
        }
        let sl = Number(f64::from(u.int(u.get(states, "length")?) as u32));
        let mut j = Number(0.0);

        while u.compare(j, sl, Comparison::Less) {
            u.iteration()?;
            this_label = u.coerce(u.plus(prefix, u.at(states, j)?), Kind::String);
            if u.truth(u.at(u.get(this, "_labelHash")?, this_label)?) {
                look = u.coerce(
                    u.add(&[
                        this_label,
                        u.text("|"),
                        state,
                        u.text("|"),
                        u.get(this, "_selected")?,
                    ]),
                    Kind::String,
                );
                if u.equals(look, u.get(this, "_look")?) {
                    return Ok(Undefined);
                }
                u.set(this, "_look", look)?;
                u.set(this, "_newFrame", this_label)?;
                u.send(this, "invalidateState", &[])?;
                return Ok(Undefined);
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.controls.ListDragSlot", "configUI", &[])?;
        u.send(this, "setState", &[u.text("up")])?;
        if u.truth(u.get(this, "itemRenderer")?) {
            u.set(this, "_rendererY", u.path(this, &["itemRenderer", "y"])?)?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.controls.ListDragSlot", "draw", &[])?;
        if u.truth(u.get(this, "_keyBadge")?) {
            u.send(this, "addChild", &[u.get(this, "_keyBadge")?])?;
        }
        if ((!(u.truth(u.get(this, "_data")?)))
            && (u.truth(u.send(this, "isInvalid", &[u.text("state")])?)))
            && (u.truth(u.get(this, "textFieldLabel")?))
        {
            u.set(
                u.get(this, "textFieldLabel")?,
                "text",
                u.get(this, "label")?,
            )?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "KEY_CLICK", u.text("quickKeyClick"))?;
        u.set(this, "KEY_SIZE", Number(13.0))?;
        u.set(this, "KEY_PAD", Number(3.0))?;
        u.set(this, "KEY_MIN_SIZE", Number(8.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_label", u.text(""))?;
        u.set(this, "statesEmpty", u.text("empty_"))?;
        u.set(this, "statesHighlighted", u.text("highlighted_"))?;
        u.set(this, "statesHighlightedEmpty", u.text("highlighted_empty_"))?;
        u.set(this, "_keyRoom", Number(0.0))?;
        u.base_init(this, "survarium.controls.ListDragSlot", &[])?;
        Ok(Undefined)
    }
}

pub mod item_paper_doll_slot {
    use super::*;
    pub const ITEM_PAPER_DOLL_SLOT: Panel = Panel {
        name: "survarium.paperdoll.ItemPaperDollSlot",
        base: "survarium.paperdoll.ItemDragSlot",
        interfaces: &[],
        shared: &[Field("_relocateArray", Kind::Reference)],
        instance: &[
            Write("highlighted", set_highlighted),
            Method("dropSlot", drop_slot),
            Method("handleDragStartEvent", handle_drag_start_event),
            Method("handleDragEndEvent", handle_drag_end_event),
            Method("handleDropEvent", handle_drop_event),
            Method("getStatePrefix", get_state_prefix),
            Method("updateSlot", update_slot),
            Method("draw", draw),
            Method("onRendererSliderChange", on_renderer_slider_change),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn set_highlighted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_highlighted", value)?;
        if u.truth(value) {
            u.send(this, "setState", &[u.text("over")])?;
        } else {
            u.send(this, "setState", &[u.text("up")])?;
        }
        Ok(Undefined)
    }

    fn drop_slot(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let forced = Flag(u.truth(args.first().copied().unwrap_or(Flag(true))));

        let item_id: Value;
        let profile_id: Value;
        let dict_id: Value;
        let target_descriptor: Value;

        let relocation: Value;
        if !(u.truth(u.get(this, "data")?)) {
            return Ok(Undefined);
        }
        let player_profile = u.cast(
            u.path(this, &["parent", "parent"])?,
            u.class("survarium.interfaces.ILocalPlayerProfile")?,
        );
        if u.truth(player_profile) {
            item_id = Number(f64::from(u.int(u.path(this, &["_data", "itemId"])?) as u32));
            profile_id = Number(f64::from(u.int(u.get(player_profile, "profileId")?) as u32));
            dict_id = Number(f64::from(u.int(u.path(this, &["_data", "dictId"])?) as u32));
            target_descriptor = Number(f64::from(u.int(Number(100.0)) as u32));

            relocation = u.send(
                u.class("survarium.data.Relocation")?,
                "move",
                &[
                    profile_id,
                    item_id,
                    dict_id,
                    u.get(this, "index")?,
                    target_descriptor,
                    u.path(this, &["_data", "condition_or_stack"])?,
                ],
            )?;
            u.set(
                u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                "_relocateArray",
                u.list(&[relocation]),
            )?;
            u.send(
                player_profile,
                "relocate",
                &[u.get(
                    u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                    "_relocateArray",
                )?],
            )?;
        }
        u.base_send(
            this,
            "survarium.paperdoll.ItemDragSlot",
            "dropSlot",
            &[forced],
        )?;
        Ok(Undefined)
    }

    fn handle_drag_start_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let _ = Value::arg(args, 0);

        _ = u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?);
        if (u.is(
            u.get(this, "owner")?,
            u.class("survarium.interfaces.ILocalPaperDoll")?,
        )) && (u.truth(u.get(this, "_data")?))
        {
            u.send(
                u.cast(
                    u.get(this, "owner")?,
                    u.class("survarium.interfaces.ILocalPaperDoll")?,
                ),
                "selectAgeements",
                &[
                    u.path(this, &["data", "category"])?,
                    u.path(this, &["data", "dictId"])?,
                    u.path(this, &["data", "oneHanded"])?,
                    Flag(true),
                    u.path(this, &["data", "itemId"])?,
                ],
            )?;
        }
        u.send(this, "setState", &[u.text("over")])?;
        u.set(this, "data", Null)?;
        Ok(Undefined)
    }

    fn handle_drag_end_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let was_valid_drop = Flag(u.truth(Value::arg(args, 1)));
        if u.is(
            u.get(this, "owner")?,
            u.class("survarium.interfaces.ILocalPaperDoll")?,
        ) {
            u.send(
                u.cast(
                    u.get(this, "owner")?,
                    u.class("survarium.interfaces.ILocalPaperDoll")?,
                ),
                "deselectAgeements",
                &[],
            )?;
        }
        u.set(this, "data", u.get(event, "dragData")?)?;
        if (u.get(event, "dropTarget")?.missing())
            || (((!(u.truth(was_valid_drop))) && (!u.get(event, "dropTarget")?.missing()))
                && (!(u.is(
                    u.get(event, "dropTarget")?,
                    u.class("survarium.interfaces.IPaperDollSlot")?,
                ))))
        {
            u.send(this, "dropSlot", &[Flag(false)])?;
        }
        Ok(Undefined)
    }

    fn handle_drop_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let mut buy_count: Value;

        let move_: Value;
        if ((u.equals(u.get(this, "enabled")?, Flag(false)))
            || (u.equals(u.get(this, "highlighted")?, Flag(false))))
            || (!(u.truth(u.get(event, "dropTarget")?)))
        {
            return Ok(Flag(false));
        }
        let player_profile = u.cast(
            u.path(this, &["parent", "parent"])?,
            u.class("survarium.interfaces.ILocalPlayerProfile")?,
        );
        let item = u.cast(
            u.get(event, "dragData")?,
            u.class("survarium.data.ItemData")?,
        );
        if !(u.truth(player_profile)) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("dropIn")])?],
            )?;
            u.set(
                this,
                "_realData",
                u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?),
            )?;
            u.set(
                this,
                "data",
                u.send(
                    u.cast(item, u.class("survarium.data.ItemData")?),
                    "clone",
                    &[],
                )?,
            )?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("dropedIn")])?],
            )?;
            return Ok(Flag(true));
        }
        u.set(
            u.get(
                u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                "_relocateArray",
            )?,
            "length",
            Number(0.0),
        )?;
        let item_id = Number(f64::from(u.int(u.get(item, "itemId")?) as u32));
        let profile_id = Number(f64::from(u.int(u.get(player_profile, "profileId")?) as u32));
        let dict_id = Number(f64::from(u.int(u.get(item, "dictId")?) as u32));
        let source_descriptor = Number(f64::from(
            u.int(u.path(event, &["dragTarget", "descriptor"])?) as u32,
        ));
        let target_descriptor: Value = if u.truth(u.get(event, "dropTarget")?) {
            Number(f64::from(
                u.int(u.path(event, &["dropTarget", "descriptor"])?) as u32,
            ))
        } else {
            Number(f64::from(u.int(Number(100.0)) as u32))
        };
        if ((u.equals(u.get(item, "descriptor")?, Number(200.0)))
            && (u.equals(u.get(this, "enabled")?, Flag(true))))
            && (u.equals(u.get(this, "highlighted")?, Flag(true)))
        {
            buy_count = Number(f64::from(u.int(u.get(item, "count")?)));
            if u.truth(u.get(item, "isStack")?) {
                buy_count = Number(f64::from(u.int(Number(-1.0))));
            }
            if (u.equals(u.get(this, "index")?, Number(7.0)))
                || (u.equals(u.get(this, "index")?, Number(10.0)))
            {
                _ = u.send(
                    u.class("survarium.data.Relocation")?,
                    "move",
                    &[
                        profile_id,
                        item_id,
                        dict_id,
                        source_descriptor,
                        target_descriptor,
                        Number(1.0),
                    ],
                )?;
                u.send(
                    this,
                    "trace_relocate",
                    &[u.get(
                        u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                        "_relocateArray",
                    )?],
                )?;
            }
            u.send(
                u.class("MainScene")?,
                "buyFunction",
                &[
                    u.get(player_profile, "profileId")?,
                    u.get(item, "itemId")?,
                    u.get(item, "dictId")?,
                    u.get(item, "descriptor")?,
                    u.path(event, &["dropTarget", "descriptor"])?,
                    buy_count,
                    u.get(item, "cost")?,
                    u.get(u.class("survarium.constants.BuyOrigin")?, "SHOP")?,
                    u.get(item, "factionId")?,
                ],
            )?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("dropIn")])?],
            )?;
            return Ok(Flag(false));
        }
        if !(u.truth(u.get(item, "isStack")?)) {
            move_ = u.send(
                u.class("survarium.data.Relocation")?,
                "move",
                &[
                    profile_id,
                    item_id,
                    dict_id,
                    source_descriptor,
                    target_descriptor,
                    Number(1.0),
                ],
            )?;
            u.set(
                u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                "_relocateArray",
                u.list(&[move_]),
            )?;

            u.send(
                this,
                "trace_relocate",
                &[u.get(
                    u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                    "_relocateArray",
                )?],
            )?;
            u.send(
                player_profile,
                "relocate",
                &[u.get(
                    u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                    "_relocateArray",
                )?],
            )?;
        } else {
            if (u.equals(u.get(this, "enabled")?, Flag(true)))
                && (u.equals(u.get(this, "highlighted")?, Flag(true)))
            {
                if (u.truth(u.get(event, "dropTarget")?))
                    && (!(u.is(
                        u.get(event, "dragTarget")?,
                        u.class("survarium.interfaces.IPaperDollSlot")?,
                    )))
                {
                    u.set(
                        u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                        "_relocateArray",
                        u.list(&[u.send(
                            u.class("survarium.data.Relocation")?,
                            "move",
                            &[
                                profile_id,
                                item_id,
                                dict_id,
                                source_descriptor,
                                target_descriptor,
                                if (u.compare(
                                    u.get(this, "index")?,
                                    Number(13.0),
                                    Comparison::GreaterEqual,
                                )) && (u.compare(
                                    u.get(this, "index")?,
                                    Number(18.0),
                                    Comparison::LessEqual,
                                )) {
                                    u.send(
                                        u.class("survarium.player.LocalPaperDoll")?,
                                        "pocketUnits",
                                        &[item],
                                    )?
                                } else {
                                    Number(1.0)
                                },
                            ],
                        )?]),
                    )?;
                    u.send(
                        this,
                        "trace_relocate",
                        &[u.get(
                            u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                            "_relocateArray",
                        )?],
                    )?;
                    u.send(
                        player_profile,
                        "relocate",
                        &[u.get(
                            u.class("survarium.paperdoll.ItemPaperDollSlot")?,
                            "_relocateArray",
                        )?],
                    )?;
                } else {
                    _ = u.send(
                        player_profile,
                        "swapQuickSlots",
                        &[source_descriptor, target_descriptor],
                    )?;
                }
            }
        }
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("dropIn")])?],
        )?;
        u.set(
            this,
            "_realData",
            u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?),
        )?;
        u.set(this, "_isTemponary", Flag(true))?;
        u.set(
            this,
            "data",
            u.send(
                u.cast(item, u.class("survarium.data.ItemData")?),
                "clone",
                &[],
            )?,
        )?;
        Ok(Flag(true))
    }

    fn get_state_prefix(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!(u.truth(u.get(this, "_data")?))) && (!(u.truth(u.get(this, "_realData")?))) {
            return Ok(u.coerce(
                if u.truth(u.get(this, "_highlighted")?) {
                    u.get(this, "statesHighlightedEmpty")?
                } else {
                    u.get(this, "statesEmpty")?
                },
                Kind::String,
            ));
        }
        if (u.truth(u.get(this, "_selected")?))
            || ((u.equals(u.get(this, "_state")?, u.text("over")))
                && (u.truth(u.get(this, "_highlighted")?)))
        {
            return Ok(u.text(""));
        }
        Ok(u.coerce(
            if (u.truth(u.get(this, "_highlighted")?)) || (u.truth(u.get(this, "_selected")?)) {
                u.get(this, "statesHighlighted")?
            } else {
                u.text("")
            },
            Kind::String,
        ))
    }

    fn update_slot(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer = u.cast(u.get(this, "itemRenderer")?, u.class("MovieClip")?);
        if (u.truth(renderer)) && (u.truth(u.get(renderer, "slider")?)) {
            u.send(
                u.get(renderer, "slider")?,
                "removeEventListener",
                &[
                    u.text("valueChange"),
                    u.get(this, "onRendererSliderChange")?,
                ],
            )?;
        }
        if u.truth(u.get(this, "_data")?) {
            u.set(this, "_content", u.path(this, &["_data", "icon"])?)?;
            u.set(u.get(this, "contentCanvas")?, "visible", Flag(false))?;
        } else {
            u.set(this, "_content", Null)?;
        }
        u.base_send(this, "survarium.paperdoll.ItemDragSlot", "updateSlot", &[])?;
        if (u.truth(renderer)) && (u.truth(u.get(renderer, "slider")?)) {
            u.send(
                u.get(renderer, "slider")?,
                "addEventListener",
                &[
                    u.text("valueChange"),
                    u.get(this, "onRendererSliderChange")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.paperdoll.ItemDragSlot", "draw", &[])?;
        Ok(Undefined)
    }

    fn on_renderer_slider_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer = u.cast(u.get(this, "itemRenderer")?, u.class("MovieClip")?);
        u.set(
            u.cast(u.get(this, "_data")?, u.class("survarium.data.ItemData")?),
            "value",
            Number(f64::from(u.int(Number(
                (u.number(u.path(renderer, &["slider", "value"])?))
                    / (u.number(u.path(renderer, &["slider", "snapInterval"])?)),
            )))),
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ButtonEvent")?,
                &[u.text("buttonClick")],
            )?],
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("Event")?, "COMPLETE")?, Flag(true)],
            )?],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_relocateArray", u.construct(u.class("Array")?, &[])?)?;
        Ok(Undefined)
    }
}

pub mod paper_doll_base {
    use super::*;
    pub const PAPER_DOLL_BASE: Panel = Panel {
        name: "survarium.paperdoll.PaperDollBase",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["survarium.interfaces.IPaperDoll"],
        shared: &[
            Field("PAPERDOLL_UPDATED", Kind::String),
            Field("UNKNOWN_NAME_SLOT", Kind::Int),
            Field("_slotNames", Kind::Reference),
            Field("QUICK_KEYS", Kind::Reference),
        ],
        instance: &[
            Field("_slots", Kind::Reference),
            Field("_dataProvider", Kind::Reference),
            Field("_slotTypes", Kind::Reference),
            Field("_slotLabels", Kind::Reference),
            Field("_slotsN", Kind::Int),
            Field("_slotsA", Kind::Int),
            Field("_firstContainer", Kind::Int),
            Field("_shownPlaces", Kind::Int),
            Field("_quickOrder", Kind::Reference),
            Field("_quickAsk", Kind::Reference),
            Field("_present", Kind::Reference),
            Field("_presentSlots", Kind::Reference),
            Field("_picker", Kind::Reference),
            Field("_kitPockets", Kind::Reference),
            Field("_cellItems", Kind::Reference),
            Field("_cellOpen", Kind::Reference),
            Field("_cellPockets", Kind::Reference),
            Method("initialize", initialize),
            Read("dataProvider", get_data_provider),
            Write("dataProvider", set_data_provider),
            Method("getSlotAt", get_slot_at),
            Method("getSlotByName", get_slot_by_name),
            Method("toString", to_string),
            Method("openSlots", open_slots),
            Method("showKitPockets", show_kit_pockets),
            Method("quickKeys", quick_keys),
            Method("onQuickKeyClick", on_quick_key_click),
            Method("closePicker", close_picker),
            Method("pickQuickKey", pick_quick_key),
            Method("labelQuickKeys", label_quick_keys),
            Method("handleDataChange", handle_data_change),
            Method("updateSlotLabels", update_slot_labels),
            Method("configSlot", config_slot),
            Method("handleSlotListeners", handle_slot_listeners),
            Method("configUI", config_ui),
            Method("sortAmmo", sort_ammo),
            Method("draw", draw),
            Method("closeQuickSlot", close_quick_slot),
            Method("handleQuickSlots", handle_quick_slots),
            Method("newItemOut", new_item_out),
            Method("newItemOver", new_item_over),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "initialize", &[])?;
        u.set(this, "_slots", u.list(&[]))?;
        u.set(this, "tabEnabled", u.set(this, "tabChildren", Flag(false))?)?;
        Ok(Undefined)
    }

    fn get_data_provider(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_dataProvider")
    }

    fn set_data_provider(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_dataProvider")?, value) {
            return Ok(Undefined);
        }
        if !u.get(this, "_dataProvider")?.missing() {
            u.send(
                u.get(this, "_dataProvider")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "handleDataChange")?,
                    Flag(false),
                ],
            )?;
        }
        u.set(this, "_dataProvider", value)?;
        if u.get(this, "_dataProvider")?.missing() {
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_dataProvider")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "handleDataChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_slot_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.at(u.get(this, "_slots")?, value)
    }

    fn get_slot_by_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        let mut index = Number(f64::from(u.int(u.send(
            u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
            "indexOf",
            &[value],
        )?)));
        if u.equals(index, Number(-1.0)) {
            index = Number(f64::from(u.int(u.get(
                u.class("survarium.paperdoll.PaperDollBase")?,
                "UNKNOWN_NAME_SLOT",
            )?)));
        }
        Ok(Number(f64::from(
            u.int(u.at(u.get(this, "_dataProvider")?, index)?),
        )))
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[PaperDollBase "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn open_slots(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slots_n = Number(f64::from(u.int(Value::arg(args, 0))));
        let slots_a = Number(f64::from(u.int(Value::arg(args, 1))));
        u.set(
            this,
            "_slotsN",
            u.send(
                u.class("survarium.constants.ProfileSlot")?,
                "pocketCount",
                &[slots_n],
            )?,
        )?;
        u.set(
            this,
            "_slotsA",
            u.send(u.class("Math")?, "max", &[Number(0.0), slots_a])?,
        )?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn show_kit_pockets(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rules = Value::arg(args, 0);
        u.set(this, "_kitPockets", rules)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn quick_keys(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let order = Value::arg(args, 0);
        let ask = Value::arg(args, 1);
        u.set(
            this,
            "_quickOrder",
            if !order.missing() {
                order
            } else {
                u.send(u.class("survarium.paperdoll.QuickOrder")?, "none", &[])?
            },
        )?;
        u.set(this, "_quickAsk", ask)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn on_quick_key_click_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let key = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(
            u.get(outer, "self")?,
            "pickQuickKey",
            &[u.get(outer, "at")?, key],
        )?;
        Ok(Undefined)
    }

    fn on_quick_key_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("at", Number(0.0)), ("self", Null)]);
        let e = Value::arg(args, 0);

        let mut key: Value;

        let slot = u.cast(
            u.get(e, "target")?,
            u.class("survarium.paperdoll.ItemDragSlot")?,
        );
        u.set(
            scope,
            "at",
            u.send(u.get(this, "_presentSlots")?, "indexOf", &[slot])?,
        )?;
        if ((slot.missing()) || (u.compare(u.get(scope, "at")?, Number(0.0), Comparison::Less)))
            || (u.get(this, "_quickAsk")?.missing())
        {
            return Ok(Undefined);
        }
        u.send(this, "closePicker", &[])?;
        let names = u.list(&[]);
        {
            let iteration_values =
                u.get(u.class("survarium.paperdoll.PaperDollBase")?, "QUICK_KEYS")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                u.send(
                    names,
                    "push",
                    &[u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[key],
                    )?],
                )?;
            }
        }
        let own = Number(f64::from(u.int(u.send(
            u.send(
                u.class("survarium.paperdoll.QuickOrder")?,
                "keys",
                &[u.get(this, "_quickOrder")?, u.get(this, "_present")?],
            )?,
            "indexOf",
            &[u.get(scope, "at")?],
        )?)));
        u.set(scope, "self", this)?;
        u.set(
            this,
            "_picker",
            u.construct(
                u.class("survarium.paperdoll.QuickKeyPicker")?,
                &[
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("st_srp_quick_key_pick")],
                    )?,
                    names,
                    own,
                    u.bind(scope, on_quick_key_click_callback),
                ],
            )?,
        )?;
        let badge = if !u.get(slot, "keyBadge")?.missing() {
            u.get(slot, "keyBadge")?
        } else {
            slot
        };
        let where_ = u.send(
            this,
            "globalToLocal",
            &[u.send(
                badge,
                "localToGlobal",
                &[u.construct(
                    u.class("Point")?,
                    &[Number(0.0), u.plus(u.get(badge, "height")?, Number(2.0))],
                )?],
            )?],
        )?;
        u.set(u.get(this, "_picker")?, "x", u.get(where_, "x")?)?;
        u.set(u.get(this, "_picker")?, "y", u.get(where_, "y")?)?;
        u.send(this, "addChild", &[u.get(this, "_picker")?])?;
        Ok(Undefined)
    }

    fn close_picker(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "_picker")?.missing() {
            u.send(u.get(this, "_picker")?, "close", &[])?;
            u.set(this, "_picker", Null)?;
        }
        Ok(Undefined)
    }

    fn pick_quick_key(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let at = Number(f64::from(u.int(Value::arg(args, 0))));
        let key = Number(f64::from(u.int(Value::arg(args, 1))));

        let order = u.send(
            u.class("survarium.paperdoll.QuickOrder")?,
            "picked",
            &[
                u.get(this, "_quickOrder")?,
                u.get(this, "_present")?,
                at,
                key,
            ],
        )?;
        if u.equals(
            u.send(u.class("survarium.paperdoll.QuickOrder")?, "code", &[order])?,
            u.send(
                u.class("survarium.paperdoll.QuickOrder")?,
                "code",
                &[u.get(this, "_quickOrder")?],
            )?,
        ) {
            return Ok(Undefined);
        }
        u.set(this, "_quickOrder", order)?;
        u.send(this, "labelQuickKeys", &[])?;
        if !u.get(this, "_quickAsk")?.missing() {
            u.send(
                this,
                "_quickAsk",
                &[u.send(u.class("survarium.paperdoll.QuickOrder")?, "code", &[order])?],
            )?;
        }
        Ok(Undefined)
    }

    fn label_quick_keys(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut at: Value;
        let keys = u.send(
            u.class("survarium.paperdoll.QuickOrder")?,
            "keys",
            &[u.get(this, "_quickOrder")?, u.get(this, "_present")?],
        )?;
        let texts = u.list(&[]);
        let mut k = Number(0.0);
        while u.compare(k, Number(6.0), Comparison::Less) {
            u.iteration()?;
            if u.compare(u.at(keys, k)?, Number(0.0), Comparison::GreaterEqual) {
                u.put(
                    texts,
                    u.at(keys, k)?,
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.at(
                            u.get(u.class("survarium.paperdoll.PaperDollBase")?, "QUICK_KEYS")?,
                            k,
                        )?],
                    )?,
                )?;
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        let mut i = Number(0.0);
        while u.compare(i, Number(6.0), Comparison::Less) {
            u.iteration()?;
            slot = u.at(u.get(this, "_slots")?, u.plus(Number(13.0), i))?;
            at = Number(f64::from(u.int(u.send(
                u.get(this, "_presentSlots")?,
                "indexOf",
                &[slot],
            )?)));
            u.set(
                slot,
                "keyLabel",
                if (u.compare(at, Number(0.0), Comparison::GreaterEqual))
                    && (!u.at(texts, at)?.missing())
                {
                    u.at(texts, at)?
                } else {
                    Null
                },
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn handle_data_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn update_slot_labels(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(
                u.class("survarium.paperdoll.PaperDollBase")?,
                &["_slotNames", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            slot = u.cast(
                u.send(
                    this,
                    "getChildByName",
                    &[u.at(
                        u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                        i,
                    )?],
                )?,
                u.class("survarium.interfaces.IPaperDollSlot")?,
            );
            if !(u.truth(slot)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                continue;
            }
            u.set(
                slot,
                "label",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.at(u.get(this, "_slotLabels")?, i)?],
                )?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn config_slot(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        u.set(
            u.cast(slot, u.class("scaleform.clik.controls.DragSlot")?),
            "dragEnabled",
            Flag(false),
        )?;
        u.set(
            u.cast(slot, u.class("scaleform.clik.controls.ToolTip")?),
            "tooltipRendererName",
            u.text("SrvItemHintRednerer"),
        )?;
        Ok(Undefined)
    }

    fn handle_slot_listeners(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        u.send(
            slot,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "newItemOver")?,
            ],
        )?;
        u.send(
            slot,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "newItemOut")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "updateSlotLabels")?, u.text("sell")],
        )?;
        u.send(
            this,
            "addEventListener",
            &[u.text("quickKeyClick"), u.get(this, "onQuickKeyClick")?],
        )?;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(
                u.class("survarium.paperdoll.PaperDollBase")?,
                &["_slotNames", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            slot = u.cast(
                u.send(
                    this,
                    "getChildByName",
                    &[u.at(
                        u.get(u.class("survarium.paperdoll.PaperDollBase")?, "_slotNames")?,
                        i,
                    )?],
                )?,
                u.class("survarium.interfaces.IPaperDollSlot")?,
            );
            if !(u.truth(slot)) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                continue;
            }
            u.set(slot, "index", i)?;
            u.set(slot, "owner", this)?;
            u.set(slot, "selected", Flag(false))?;
            u.set(
                slot,
                "label",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.at(u.get(this, "_slotLabels")?, i)?],
                )?,
            )?;
            u.put(u.get(this, "_slots")?, i, slot)?;
            u.send(this, "handleSlotListeners", &[slot])?;
            u.send(this, "configSlot", &[slot])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn sort_ammo(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let newslots: Value;
        let newitems: Value;
        let new_items_l: Value;
        let mut i: Value;
        let slots_l: Value;
        let mut j: Value;
        let mut new_slot_data: Value;
        let mut slot: Value;
        let mut slot_data: Value;
        let mut is_ammo_slot: Value;
        let mut shown: Value;
        let mut open: Value;
        let mut pockets: Value;
        let rules: Value;
        u.base_send(this, "scaleform.clik.core.UIComponent", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            rules = u.coerce(
                u.get(
                    if !u.get(this, "_kitPockets")?.missing() {
                        u.get(this, "_kitPockets")?
                    } else {
                        u.send(u.class("survarium.controls.PlayerInfo")?, "pockets", &[])?
                    },
                    "key",
                )?,
                Kind::String,
            );
            newslots = u.construct(u.class("Array")?, &[])?;
            u.send(this, "sortAmmo", &[])?;
            newitems = u.get(this, "_dataProvider")?;
            if !u.get(this, "_dataProvider")?.missing() {
                new_items_l = Number(f64::from(u.int(u.get(newitems, "length")?) as u32));
                i = Number(0.0);

                while u.compare(i, new_items_l, Comparison::Less) {
                    u.iteration()?;
                    slot_data = u.at(newitems, i)?;
                    if u.truth(u.get(slot_data, "additionalSlots")?) {
                        j = Number(0.0);

                        while u.compare(
                            j,
                            u.path(slot_data, &["additionalSlots", "length"])?,
                            Comparison::Less,
                        ) {
                            u.iteration()?;
                            new_slot_data = u.send(slot_data, "clone", &[])?;
                            u.set(new_slot_data, "additionalSlots", Null)?;
                            u.set(new_slot_data, "enabled", Flag(false))?;
                            u.set(
                                new_slot_data,
                                "slotId",
                                u.at(u.get(slot_data, "additionalSlots")?, j)?,
                            )?;
                            u.put(newslots, u.get(new_slot_data, "slotId")?, new_slot_data)?;
                            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                        }
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
                i = Number(0.0);

                while u.compare(i, new_items_l, Comparison::Less) {
                    u.iteration()?;
                    u.put(
                        newslots,
                        u.get(u.at(newitems, i)?, "slotId")?,
                        u.at(newitems, i)?,
                    )?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
                slots_l = Number(f64::from(u.int(u.path(this, &["_slots", "length"])?) as u32));
                i = Number(0.0);

                while u.compare(i, slots_l, Comparison::Less) {
                    u.iteration()?;
                    slot = u.cast(
                        u.at(u.get(this, "_slots")?, i)?,
                        u.class("survarium.interfaces.IPaperDollSlot")?,
                    );
                    if !(u.truth(slot)) {
                        i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                        continue;
                    }
                    if ((u.truth(u.send(
                        u.class("survarium.constants.ProfileSlot")?,
                        "isPocket",
                        &[i],
                    )?)) && (u.is(slot, u.class("survarium.paperdoll.ItemDragSlot")?)))
                        && (u.is(
                            u.get(
                                u.cast(slot, u.class("survarium.paperdoll.ItemDragSlot")?),
                                "itemRenderer",
                            )?,
                            u.class("survarium.controls.ItemRendererQSlot")?,
                        ))
                    {
                        u.set(
                            u.cast(
                                u.get(
                                    u.cast(slot, u.class("survarium.paperdoll.ItemDragSlot")?),
                                    "itemRenderer",
                                )?,
                                u.class("survarium.controls.ItemRendererQSlot")?,
                            ),
                            "pockets",
                            u.get(this, "_kitPockets")?,
                        )?;
                    }
                    slot_data = u.at(newslots, i)?;
                    is_ammo_slot = Flag(u.truth({
                        let test = slot_data;
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(u.get(slot_data, "superCategory")?, Number(5.0)))
                        }
                    }));
                    shown = if (u.truth(slot_data))
                        && (((u.truth(is_ammo_slot))
                            && (!u.equals(u.get(slot_data, "value")?, Number(0.0))))
                            || (!(u.truth(is_ammo_slot))))
                    {
                        slot_data
                    } else {
                        Null
                    };
                    open = Flag(u.truth(if !shown.missing() {
                        u.get(shown, "enabled")?
                    } else {
                        Flag(true)
                    }));
                    pockets = u.coerce(
                        if u.truth(u.send(
                            u.class("survarium.constants.ProfileSlot")?,
                            "isPocket",
                            &[i],
                        )?) {
                            rules
                        } else {
                            u.text("")
                        },
                        Kind::String,
                    );
                    if (((((u.compare(
                        i,
                        u.path(this, &["_cellItems", "length"])?,
                        Comparison::Less,
                    )) && (u.equals(u.at(u.get(this, "_cellItems")?, i)?, shown)))
                        && (u.equals(u.get(slot, "data")?, shown)))
                        && (u.equals(u.at(u.get(this, "_cellOpen")?, i)?, open)))
                        && (u.equals(u.at(u.get(this, "_cellPockets")?, i)?, pockets)))
                        && (!(u.truth(u.send(slot, "isTemponary", &[])?)))
                    {
                        i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                        continue;
                    }
                    u.put(u.get(this, "_cellItems")?, i, shown)?;
                    u.put(u.get(this, "_cellOpen")?, i, open)?;
                    u.put(u.get(this, "_cellPockets")?, i, pockets)?;
                    u.send(slot, "setData", &[shown])?;
                    u.set(slot, "enabled", open)?;
                    u.send(slot, "invalidateData", &[])?;
                    u.send(slot, "validateNow", &[])?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
            }
            u.send(this, "handleQuickSlots", &[])?;
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("Event")?,
                    &[u.get(
                        u.class("survarium.paperdoll.PaperDollBase")?,
                        "PAPERDOLL_UPDATED",
                    )?],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn close_quick_slot(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let slot = Value::arg(args, 0);
        u.send(slot, "dropSlot", &[])?;
        Ok(Undefined)
    }

    fn handle_quick_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot: Value;

        let empty = u.list(&[]);
        u.set(this, "_present", u.list(&[]))?;
        u.set(this, "_presentSlots", u.list(&[]))?;
        u.send(this, "closePicker", &[])?;
        let labels = u.list(&[]);
        let mut i = Number(0.0);
        while u.compare(i, Number(6.0), Comparison::Less) {
            u.iteration()?;
            slot = u.at(u.get(this, "_slots")?, u.plus(Number(13.0), i))?;
            u.set(slot, "artifact", Flag(false))?;
            u.set(
                slot,
                "visible",
                u.set(
                    slot,
                    "enabled",
                    Flag(u.compare(i, u.get(this, "_slotsN")?, Comparison::Less)),
                )?,
            )?;
            u.put(
                labels,
                i,
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("filter_items")],
                )?,
            )?;
            if (u.compare(i, u.get(this, "_slotsN")?, Comparison::GreaterEqual))
                && (!u.get(slot, "data")?.missing())
            {
                u.send(this, "closeQuickSlot", &[slot])?;
            }
            if (u.compare(i, u.get(this, "_slotsN")?, Comparison::Less))
                && (!u.get(slot, "data")?.missing())
            {
                if !u.equals(
                    u.get(
                        u.cast(u.get(slot, "data")?, u.class("survarium.data.ItemData")?),
                        "quickSlotItemSize",
                    )?,
                    Number(2.0),
                ) {
                    u.send(
                        u.get(this, "_present")?,
                        "push",
                        &[u.send(u.class("survarium.paperdoll.QuickOrder")?, "pocket", &[i])?],
                    )?;
                    u.send(u.get(this, "_presentSlots")?, "push", &[slot])?;
                }
            } else {
                u.send(empty, "push", &[i])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        let held = Number(f64::from(
            u.int(Number((6.0) - (u.number(u.get(empty, "length")?)))),
        ));
        let containers = Number(f64::from(u.int(u.send(
            u.class("survarium.constants.ProfileSlot")?,
            "artifactCount",
            &[held, u.get(this, "_slotsA")?],
        )?)));
        u.set(
            this,
            "_shownPlaces",
            u.send(
                u.class("Math")?,
                "min",
                &[Number(6.0), u.plus(u.get(this, "_slotsN")?, containers)],
            )?,
        )?;
        u.set(this, "_firstContainer", Number(-1.0))?;
        let free = Number(f64::from(u.int(Number(
            ((u.number(u.get(this, "_shownPlaces")?)) - (u.number(held))) - (u.number(containers)),
        ))));
        let mut n = Number(0.0);
        while u.compare(n, containers, Comparison::Less) {
            u.iteration()?;
            i = Number(f64::from(u.int(u.at(empty, u.plus(free, n))?)));
            slot = u.at(u.get(this, "_slots")?, u.plus(Number(13.0), i))?;
            u.set(slot, "visible", Flag(true))?;
            if u.compare(
                u.get(this, "_firstContainer")?,
                Number(0.0),
                Comparison::Less,
            ) {
                u.set(this, "_firstContainer", i)?;
            }
            u.put(
                labels,
                i,
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("pd_artifact")],
                )?,
            )?;
            u.set(slot, "artifact", Flag(true))?;
            u.send(
                u.get(this, "_present")?,
                "push",
                &[u.send(
                    u.class("survarium.paperdoll.QuickOrder")?,
                    "container",
                    &[n],
                )?],
            )?;
            u.send(u.get(this, "_presentSlots")?, "push", &[slot])?;
            n = Number(f64::from(u.int(Number((u.number(n)) + 1.0))));
        }
        i = Number(0.0);
        while u.compare(i, Number(6.0), Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(u.get(this, "_slots")?, u.plus(Number(13.0), i))?,
                "label",
                u.at(labels, i)?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "labelQuickKeys", &[])?;
        Ok(Undefined)
    }

    fn new_item_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        if (!(u.truth(e))) || (!(u.truth(u.get(e, "target")?))) {
            return Ok(Undefined);
        }
        _ = u.get(e, "target")?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ListEvent")?,
                &[
                    u.text("itemRollOut"),
                    Flag(true),
                    Flag(false),
                    u.path(e, &["target", "index"])?,
                    Number(-1.0),
                    Number(-1.0),
                    u.cast(
                        u.get(e, "target")?,
                        u.class("scaleform.clik.interfaces.IListItemRenderer")?,
                    ),
                    u.path(e, &["target", "data"])?,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn new_item_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        if (!(u.truth(e))) || (!(u.truth(u.get(e, "target")?))) {
            return Ok(Undefined);
        }
        _ = u.get(e, "target")?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.ListEvent")?,
                &[
                    u.text("itemRollOver"),
                    Flag(true),
                    Flag(false),
                    u.path(e, &["target", "index"])?,
                    Number(-1.0),
                    Number(-1.0),
                    u.cast(
                        u.get(e, "target")?,
                        u.class("scaleform.clik.interfaces.IListItemRenderer")?,
                    ),
                    u.path(e, &["target", "data"])?,
                ],
            )?],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PAPERDOLL_UPDATED", u.text("paperDollUpdated"))?;
        u.set(this, "UNKNOWN_NAME_SLOT", Number(1.0))?;
        u.set(
            this,
            "_slotNames",
            u.list(&[
                u.text("slotHead"),
                u.text("slotMask"),
                u.text("slotBody"),
                u.text("slotBack"),
                u.text("slotLegs"),
                u.text("slotArms"),
                u.text("slotFoot"),
                u.text("slotWpn1"),
                u.text("slotWpn1A1"),
                u.text("slotWpn1A2"),
                u.text("slotWpn2"),
                u.text("slotWpn2A1"),
                u.text("slotWpn2A2"),
                u.text("slotQck1"),
                u.text("slotQck2"),
                u.text("slotQck3"),
                u.text("slotQck4"),
                u.text("slotQck5"),
                u.text("slotQck6"),
                u.text("slotWpn5"),
                u.text("slotWpn6"),
                u.text("slotWpn7"),
                u.text("slotWpn8"),
            ]),
        )?;
        u.set(
            this,
            "QUICK_KEYS",
            u.list(&[
                u.text("st_srp_quick_key_1"),
                u.text("st_srp_quick_key_2"),
                u.text("st_srp_quick_key_3"),
                u.text("st_srp_quick_key_4"),
                u.text("st_srp_quick_key_5"),
                u.text("st_srp_quick_key_6"),
            ]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_slots", u.list(&[]))?;
        u.set(
            this,
            "_slotTypes",
            u.list(&[
                u.text("head"),
                u.text("mask"),
                u.text("torso"),
                u.text("back"),
                u.text("legs"),
                u.text("hands"),
                u.text("foot"),
                u.text("weapon"),
                u.text("ammo"),
                u.text("ammo"),
                u.text("weapon"),
                u.text("ammo"),
                u.text("ammo"),
                u.text("slot"),
                u.text("slot"),
                u.text("slot"),
                u.text("slot"),
                u.text("slot"),
                u.text("slot"),
            ]),
        )?;
        u.set(
            this,
            "_slotLabels",
            u.list(&[
                u.text("filter_helmet"),
                u.text("filter_mask"),
                u.text("filter_body_armor"),
                u.text("filter_rig"),
                u.text("filter_pants"),
                u.text("filter_gloves"),
                u.text("filter_boots"),
                u.text("pd_weapon"),
                u.text("pd_ammo"),
                u.text("pd_ammo"),
                u.text("pd_weapon"),
                u.text("pd_ammo"),
                u.text("pd_ammo"),
                u.text("pd_artifact"),
                u.text("pd_artifact"),
                u.text("pd_artifact"),
                u.text("pd_artifact"),
                u.text("pd_artifact"),
                u.text("pd_artifact"),
                u.text("pd_ammo"),
                u.text("pd_ammo"),
                u.text("pd_ammo"),
                u.text("pd_ammo"),
            ]),
        )?;
        u.set(
            this,
            "_quickOrder",
            u.send(u.class("survarium.paperdoll.QuickOrder")?, "none", &[])?,
        )?;
        u.set(this, "_present", u.list(&[]))?;
        u.set(this, "_presentSlots", u.list(&[]))?;
        u.set(this, "_cellItems", u.list(&[]))?;
        u.set(this, "_cellOpen", u.list(&[]))?;
        u.set(this, "_cellPockets", u.list(&[]))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod quick_key_picker {
    use super::*;
    pub const QUICK_KEY_PICKER: Panel = Panel {
        name: "survarium.paperdoll.QuickKeyPicker",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("PAD", Kind::Int),
            Field("GAP", Kind::Int),
            Field("TEXT_SIZE", Kind::Int),
            Field("LIT", Kind::Uint),
            Method("text", text),
        ],
        instance: &[
            Field("_picked", Kind::Reference),
            Method("chip", chip),
            Method("pick", pick),
            Method("close", close),
            Method("onChip", on_chip),
            Method("onAdded", on_added),
            Method("onRemoved", on_removed),
            Method("onStageDown", on_stage_down),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let color = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let t = u.construct(u.class("TextField")?, &[])?;
        u.set(
            t,
            "defaultTextFormat",
            u.construct(
                u.class("TextFormat")?,
                &[
                    u.text("Calibri"),
                    u.get(this, "TEXT_SIZE")?,
                    color,
                    Flag(true),
                ],
            )?,
        )?;
        u.set(t, "embedFonts", Flag(true))?;
        u.set(t, "selectable", Flag(false))?;
        u.set(t, "mouseEnabled", Flag(false))?;
        u.set(t, "autoSize", u.get(u.class("TextFieldAutoSize")?, "LEFT")?)?;
        u.set(t, "text", value)?;
        Ok(t)
    }

    fn chip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let own = Flag(u.truth(Value::arg(args, 1)));

        let s = u.construct(u.class("Sprite")?, &[])?;
        let t = u.send(
            u.class("survarium.paperdoll.QuickKeyPicker")?,
            "text",
            &[value, Number(15132390.0)],
        )?;
        u.set(
            t,
            "x",
            u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "PAD")?,
        )?;
        u.send(s, "addChild", &[t])?;
        let w = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                Number(20.0),
                u.add(&[
                    u.send(u.class("Math")?, "ceil", &[u.get(t, "textWidth")?])?,
                    Number(
                        (2.0)
                            * (u.number(
                                u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "PAD")?,
                            )),
                    ),
                    Number(2.0),
                ]),
            ],
        )?));
        let h = Number(u.number(u.plus(
            u.send(u.class("Math")?, "ceil", &[u.get(t, "textHeight")?])?,
            Number(4.0),
        )));
        u.send(
            u.get(s, "graphics")?,
            "beginFill",
            &[
                if u.truth(own) {
                    u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "LIT")?
                } else {
                    Number(0.0)
                },
                if u.truth(own) {
                    Number(0.9)
                } else {
                    Number(0.6)
                },
            ],
        )?;
        u.send(
            u.get(s, "graphics")?,
            "lineStyle",
            &[
                Number(1.0),
                if u.truth(own) {
                    Number(9418715.0)
                } else {
                    Number(4871001.0)
                },
            ],
        )?;
        u.send(
            u.get(s, "graphics")?,
            "drawRect",
            &[Number(0.0), Number(0.0), w, h],
        )?;
        u.send(u.get(s, "graphics")?, "endFill", &[])?;
        u.set(s, "mouseChildren", Flag(false))?;
        u.set(s, "buttonMode", Flag(true))?;
        u.send(
            s,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onChip")?,
            ],
        )?;
        Ok(s)
    }

    fn pick(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let k = Number(f64::from(u.int(Value::arg(args, 0))));

        let picked = u.get(this, "_picked")?;
        u.send(this, "close", &[])?;
        if !picked.missing() {
            u.call(picked, &[k])?;
        }
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_picked", Null)?;
        if !u.get(this, "parent")?.missing() {
            u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        }
        Ok(Undefined)
    }

    fn on_chip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.send(e, "stopPropagation", &[])?;
        u.send(
            this,
            "pick",
            &[Number(f64::from(u.int(u.send(
                u.string(u.get(
                    u.cast(u.get(e, "currentTarget")?, u.class("DisplayObject")?),
                    "name",
                )?),
                "substr",
                &[Number(3.0)],
            )?)))],
        )?;
        Ok(Undefined)
    }

    fn on_added(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "onStageDown")?,
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn on_removed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !u.get(this, "stage")?.missing() {
            u.send(
                u.get(this, "stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "onStageDown")?,
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_stage_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        let mut at = u.cast(u.get(e, "target")?, u.class("DisplayObject")?);

        while !at.missing() {
            u.iteration()?;
            if u.equals(at, this) {
                return Ok(Undefined);
            }
            at = u.get(at, "parent")?;
        }
        u.send(this, "close", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PAD", Number(4.0))?;
        u.set(this, "GAP", Number(3.0))?;
        u.set(this, "TEXT_SIZE", Number(13.0))?;
        u.set(this, "LIT", Number(3829413.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let title = u.coerce(Value::arg(args, 0), Kind::String);
        let names = Value::arg(args, 1);
        let own = Number(f64::from(u.int(Value::arg(args, 2))));
        let picked = Value::arg(args, 3);

        let mut chip: Value;

        u.base_init(this, "Sprite", &[])?;
        u.set(this, "_picked", picked)?;
        let head = u.send(
            u.class("survarium.paperdoll.QuickKeyPicker")?,
            "text",
            &[title, Number(11055286.0)],
        )?;
        u.set(
            head,
            "x",
            u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "PAD")?,
        )?;
        u.set(
            head,
            "y",
            Number(
                (u.number(u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "PAD")?)) - (2.0),
            ),
        )?;
        u.send(this, "addChild", &[head])?;
        let mut x = Number(u.number(u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "PAD")?));
        let y = Number(u.number(u.add(&[
            u.get(head, "y")?,
            u.send(u.class("Math")?, "ceil", &[u.get(head, "textHeight")?])?,
            u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "GAP")?,
        ])));
        let mut h = Number(0.0);
        let mut k = Number(0.0);
        while u.compare(k, u.get(names, "length")?, Comparison::Less) {
            u.iteration()?;
            chip = u.send(
                this,
                "chip",
                &[u.string(u.at(names, k)?), Flag(u.equals(k, own))],
            )?;
            u.set(chip, "x", x)?;
            u.set(chip, "y", y)?;
            u.set(chip, "name", u.plus(u.text("key"), k))?;
            u.send(this, "addChild", &[chip])?;
            x = Number(u.number(u.plus(
                x,
                u.plus(
                    u.get(chip, "width")?,
                    u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "GAP")?,
                ),
            )));
            h = Number(u.number(u.send(u.class("Math")?, "max", &[h, u.get(chip, "height")?])?));
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        let w = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                u.plus(
                    Number(
                        (u.number(x))
                            - (u.number(
                                u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "GAP")?,
                            )),
                    ),
                    u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "PAD")?,
                ),
                u.add(&[
                    u.get(head, "x")?,
                    u.get(head, "width")?,
                    u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "PAD")?,
                ]),
            ],
        )?));
        u.send(
            u.get(this, "graphics")?,
            "beginFill",
            &[Number(1316891.0), Number(0.94)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "lineStyle",
            &[Number(1.0), Number(4871001.0)],
        )?;
        u.send(
            u.get(this, "graphics")?,
            "drawRect",
            &[
                Number(0.0),
                Number(0.0),
                w,
                u.add(&[
                    y,
                    h,
                    u.get(u.class("survarium.paperdoll.QuickKeyPicker")?, "PAD")?,
                ]),
            ],
        )?;
        u.send(u.get(this, "graphics")?, "endFill", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "onAdded")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "onRemoved")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod quick_order {
    use super::*;
    pub const QUICK_ORDER: Panel = Panel {
        name: "survarium.paperdoll.QuickOrder",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("KEYS", Kind::Int),
            Field("OLD_TANK", Kind::Int),
            Field("CODES", Kind::Int),
            Method("pocket", pocket),
            Method("container", container),
            Method("none", none),
            Method("ofCode", of_code),
            Method("code", code),
            Method("keys", keys),
            Method("picked", picked),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn pocket(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(u.plus(Number(1.0), index)))))
    }

    fn container(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0))));
        Ok(Number(f64::from(u.int(u.plus(Number(8.0), index)))))
    }

    fn none(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.list(&[
            Number(0.0),
            Number(0.0),
            Number(0.0),
            Number(0.0),
            Number(0.0),
            Number(0.0),
        ]))
    }

    fn of_code(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let code = Number(u.number(Value::arg(args, 0)));

        let mut digit: Value;
        let keys = u.list(&[]);
        let mut rest = Number(u.number(u.send(u.class("Math")?, "floor", &[code])?));
        if u.compare(rest, Number(0.0), Comparison::Less) {
            return Ok(Null);
        }
        let mut k = Number(0.0);
        while u.compare(k, u.get(this, "KEYS")?, Comparison::Less) {
            u.iteration()?;
            digit = Number(f64::from(u.int(Number(f64::from(
                u.int(Number((u.number(rest)) % (u.number(u.get(this, "CODES")?)))),
            )))));
            rest = Number(u.number(u.send(
                u.class("Math")?,
                "floor",
                &[Number((u.number(rest)) / (u.number(u.get(this, "CODES")?)))],
            )?));
            if u.equals(digit, u.get(this, "OLD_TANK")?) {
                digit = Number(0.0);
            }
            if (!u.equals(digit, Number(0.0)))
                && (u.compare(
                    u.send(keys, "indexOf", &[digit])?,
                    Number(0.0),
                    Comparison::GreaterEqual,
                ))
            {
                return Ok(Null);
            }
            u.send(keys, "push", &[digit])?;
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        Ok(if u.equals(rest, Number(0.0)) {
            keys
        } else {
            Null
        })
    }

    fn code(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let order = Value::arg(args, 0);

        let mut out = Number(0.0);
        let mut k = Number(f64::from(
            u.int(Number((u.number(u.get(this, "KEYS")?)) - (1.0))),
        ));
        while u.compare(k, Number(0.0), Comparison::GreaterEqual) {
            u.iteration()?;
            out = Number(u.number(u.plus(
                Number((u.number(out)) * (u.number(u.get(this, "CODES")?))),
                Number(f64::from(u.int(u.at(order, k)?))),
            )));
            k = Number(f64::from(u.int(Number((u.number(k)) - 1.0))));
        }
        Ok(Number(u.number(out)))
    }

    fn keys(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let order = Value::arg(args, 0);
        let present = Value::arg(args, 1);

        let mut at: Value;
        let mut free: Value;
        let n = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "min",
            &[u.get(this, "KEYS")?, u.get(present, "length")?],
        )?)));
        let out = u.list(&[]);
        let mut k = Number(0.0);
        while u.compare(k, u.get(this, "KEYS")?, Comparison::Less) {
            u.iteration()?;
            u.send(out, "push", &[Number(-1.0)])?;
            if u.equals(Number(f64::from(u.int(u.at(order, k)?))), Number(0.0)) {
                k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
                continue;
            }
            at = Number(0.0);
            while u.compare(at, n, Comparison::Less) {
                u.iteration()?;
                if u.equals(
                    Number(f64::from(u.int(u.at(present, at)?))),
                    Number(f64::from(u.int(u.at(order, k)?))),
                ) {
                    u.put(out, k, at)?;
                    break;
                }
                at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        at = Number(0.0);
        while u.compare(at, n, Comparison::Less) {
            u.iteration()?;
            if u.compare(
                u.send(out, "indexOf", &[at])?,
                Number(0.0),
                Comparison::GreaterEqual,
            ) {
                at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
                continue;
            }
            free = Number(f64::from(u.int(u.send(out, "indexOf", &[Number(-1.0)])?)));
            if u.compare(free, Number(0.0), Comparison::GreaterEqual) {
                u.put(out, free, at)?;
            }
            at = Number(f64::from(u.int(Number((u.number(at)) + 1.0))));
        }
        Ok(out)
    }

    fn picked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let order = Value::arg(args, 0);
        let present = Value::arg(args, 1);
        let at = Number(f64::from(u.int(Value::arg(args, 2))));
        let key = Number(f64::from(u.int(Value::arg(args, 3))));

        let now = u.send(this, "keys", &[order, present])?;
        let from = Number(f64::from(u.int(u.send(now, "indexOf", &[at])?)));
        if (((u.compare(from, Number(0.0), Comparison::Less))
            || (u.compare(key, Number(0.0), Comparison::Less)))
            || (u.compare(key, u.get(this, "KEYS")?, Comparison::GreaterEqual)))
            || (u.equals(Number(f64::from(u.int(u.at(present, at)?))), Number(0.0)))
        {
            return Ok(order);
        }
        let places = u.list(&[]);
        let mut k = Number(0.0);
        while u.compare(k, u.get(this, "KEYS")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                places,
                "push",
                &[
                    if u.compare(u.at(now, k)?, Number(0.0), Comparison::GreaterEqual) {
                        Number(f64::from(u.int(u.at(present, u.at(now, k)?)?)))
                    } else {
                        Number(0.0)
                    },
                ],
            )?;
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        let held = Number(f64::from(u.int(u.at(places, key)?)));
        u.put(places, key, u.at(places, from)?)?;
        u.put(places, from, held)?;
        Ok(places)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "KEYS", Number(6.0))?;
        u.set(this, "OLD_TANK", Number(7.0))?;
        u.set(this, "CODES", Number(14.0))?;
        Ok(Undefined)
    }
}
