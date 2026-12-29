use super::*;

pub mod item_drag_slot {
    use super::*;
    pub const ITEM_DRAG_SLOT: Panel = Panel {
        name: "survarium.paperdoll.ItemDragSlot",
        base: "survarium.controls.ListDragSlot",
        interfaces: &["survarium.interfaces.IPaperDollSlot"],
        shared: &[],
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
            Write("label", set_label),
            Read("label", get_label),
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
        start: None,
        create: Some(build),
    };

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_label", value)?;
        u.send(this, "invalidateState", &[])?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_label")?, Kind::String))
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
        let value = Value::arg(args, 0);

        let mut i = Number(0.0);
        while u.compare(i, u.get(value, "length")?, Comparison::Less) {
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_label", u.text(""))?;
        u.set(this, "statesEmpty", u.text("empty_"))?;
        u.set(this, "statesHighlighted", u.text("highlighted_"))?;
        u.set(this, "statesHighlightedEmpty", u.text("highlighted_empty_"))?;
        u.base_init(this, "survarium.controls.ListDragSlot", &[])?;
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
            Field("QUICK_SLOT_OFFSET", Kind::Int),
            Field("QUICK_SLOT_END", Kind::Int),
            Field("_slotNames", Kind::Reference),
        ],
        instance: &[
            Field("_slots", Kind::Reference),
            Field("_dataProvider", Kind::Reference),
            Field("_slotTypes", Kind::Reference),
            Field("_slotLabels", Kind::Reference),
            Field("_slotsN", Kind::Int),
            Field("_slotsA", Kind::Int),
            Method("initialize", initialize),
            Read("dataProvider", get_data_provider),
            Write("dataProvider", set_data_provider),
            Method("getSlotAt", get_slot_at),
            Method("getSlotByName", get_slot_by_name),
            Method("toString", to_string),
            Method("openSlots", open_slots),
            Method("handleDataChange", handle_data_change),
            Method("updateSlotLabels", update_slot_labels),
            Method("configSlot", config_slot),
            Method("handleSlotListeners", handle_slot_listeners),
            Method("configUI", config_ui),
            Method("sortAmmo", sort_ammo),
            Method("draw", draw),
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
            index = Number(f64::from(u.int(Number(1.0))));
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
        u.set(this, "_slotsN", slots_n)?;
        u.set(this, "_slotsA", slots_a)?;
        u.send(this, "invalidateData", &[])?;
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
        u.base_send(this, "scaleform.clik.core.UIComponent", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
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
                    slot_data = u.at(newslots, i)?;
                    is_ammo_slot = Flag(u.truth({
                        let test = slot_data;
                        if !u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(u.get(slot_data, "superCategory")?, Number(3.0)))
                        }
                    }));
                    if (u.truth(slot_data))
                        && (((u.truth(is_ammo_slot))
                            && (!u.equals(u.get(slot_data, "value")?, Number(0.0))))
                            || (!(u.truth(is_ammo_slot))))
                    {
                        u.send(slot, "setData", &[slot_data])?;
                        u.set(slot, "enabled", u.get(slot_data, "enabled")?)?;
                    } else {
                        u.send(slot, "setData", &[Null])?;
                        u.set(slot, "enabled", Flag(true))?;
                    }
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

    fn handle_quick_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut slot_renderer: Value;
        let slots = Number(f64::from(
            u.int(u.plus(u.get(this, "_slotsN")?, u.get(this, "_slotsA")?)),
        ));
        let mut i = Number(f64::from(u.int(Number(1.0)) as u32));

        while u.compare(
            i,
            u.get(
                u.class("survarium.paperdoll.PaperDollBase")?,
                "QUICK_SLOT_END",
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            slot_renderer = u.at(
                u.get(this, "_slots")?,
                u.plus(
                    i,
                    u.get(
                        u.class("survarium.paperdoll.PaperDollBase")?,
                        "QUICK_SLOT_OFFSET",
                    )?,
                ),
            )?;
            if u.compare(i, slots, Comparison::Greater) {
                if u.truth(u.get(slot_renderer, "data")?) {
                    u.send(slot_renderer, "dropSlot", &[])?;
                }
                u.set(slot_renderer, "enabled", Flag(false))?;
                u.set(slot_renderer, "artifact", Flag(false))?;
                u.set(slot_renderer, "visible", Flag(false))?;
            } else {
                u.set(slot_renderer, "visible", Flag(true))?;
                if u.compare(i, u.get(this, "_slotsN")?, Comparison::Greater) {
                    u.set(
                        slot_renderer,
                        "label",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("pd_artifact")],
                        )?,
                    )?;
                    u.set(slot_renderer, "artifact", Flag(true))?;
                    if u.truth(u.get(slot_renderer, "data")?) {
                        u.send(slot_renderer, "dropSlot", &[])?;
                    }
                    u.set(slot_renderer, "enabled", Flag(false))?;
                } else {
                    u.set(
                        slot_renderer,
                        "label",
                        u.send(
                            u.class("survarium.data.LocalizationData")?,
                            "getName",
                            &[u.text("filter_items")],
                        )?,
                    )?;
                    u.set(slot_renderer, "artifact", Flag(false))?;
                    u.set(slot_renderer, "enabled", Flag(true))?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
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
        u.set(this, "QUICK_SLOT_OFFSET", Number(12.0))?;
        u.set(this, "QUICK_SLOT_END", Number(7.0))?;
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
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod paper_doll_hud {
    use super::*;
    pub const PAPER_DOLL_HUD: Panel = Panel {
        name: "survarium.paperdoll.PaperDollHUD",
        base: "survarium.paperdoll.PaperDollBase",
        interfaces: &["survarium.interfaces.IPaperDoll"],
        shared: &[],
        instance: &[
            Field("itemsBack", Kind::Reference),
            Method("handleQuickSlots", handle_quick_slots),
        ],
        start: None,
        create: None,
    };

    fn handle_quick_slots(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.paperdoll.PaperDollBase",
            "handleQuickSlots",
            &[],
        )?;
        let slots = Number(f64::from(
            u.int(u.plus(u.get(this, "_slotsN")?, u.get(this, "_slotsA")?)),
        ));
        u.set(
            u.get(this, "itemsBack")?,
            "height",
            u.add(&[
                Number(10.0),
                Number((27.0) * (u.number(slots))),
                Number(9.0),
            ]),
        )?;
        u.set(
            u.get(this, "itemsBack")?,
            "visible",
            Flag(u.compare(slots, Number(0.0), Comparison::Greater)),
        )?;
        Ok(Undefined)
    }
}
