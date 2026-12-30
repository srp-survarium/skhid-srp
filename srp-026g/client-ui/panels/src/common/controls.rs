use super::*;

pub mod dropdown_menu_styled {
    use super::*;
    pub const DROPDOWN_MENU_STYLED: Panel = Panel {
        name: "survarium.controls.DropdownMenuStyled",
        base: "scaleform.clik.controls.DropdownMenu",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldLabel", Kind::Reference),
            Field("styleSheet", Kind::Reference),
            Write("label", set_label),
            Method("configUI", config_ui),
            Method("updateAfterStateChange", update_after_state_change),
            Method("updateText", update_text),
        ],
        start: None,
        create: Some(build),
    };

    fn set_label(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_set(this, "scaleform.clik.controls.DropdownMenu", "label", value)?;
        if u.truth(u.get(this, "textFieldLabel")?) {
            u.set(u.get(this, "textFieldLabel")?, "text", value)?;
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!(u.truth(u.get(this, "constraintsDisabled")?)))
            && (u.truth(u.get(this, "textFieldLabel")?))
        {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textFieldLabel"),
                    u.get(this, "textFieldLabel")?,
                    Number(f64::from(1_i32 | 2_i32)),
                ],
            )?;
        }
        if (!(u.truth(u.get(this, "constraintsDisabled")?))) && (u.truth(u.get(this, "textField")?))
        {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textField"),
                    u.get(this, "textField")?,
                    Number(f64::from(1_i32 | 2_i32)),
                ],
            )?;
        }
        u.base_send(
            this,
            "scaleform.clik.controls.DropdownMenu",
            "configUI",
            &[],
        )?;
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.DropdownMenu",
            "updateAfterStateChange",
            &[],
        )?;
        if ((!u.get(this, "constraints")?.missing())
            && (!(u.truth(u.get(this, "constraintsDisabled")?))))
            && (!u.get(this, "textFieldLabel")?.missing())
        {
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("textFieldLabel"), u.get(this, "textFieldLabel")?],
            )?;
        }
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "textField")?,
            "styleSheet",
            u.get(this, "styleSheet")?,
        )?;
        u.base_send(
            this,
            "scaleform.clik.controls.DropdownMenu",
            "updateText",
            &[],
        )?;
        u.set(
            this,
            "alpha",
            if u.truth(u.get(this, "enabled")?) {
                Number(1.0)
            } else {
                Number(0.7)
            },
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.DropdownMenu", &[])?;
        u.set(
            this,
            "styleSheet",
            u.construct(u.class("StyleSheet")?, &[])?,
        )?;
        let mut style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#F4B717"))?;
        u.set(style_object, "size", Number(14.0))?;
        u.send(
            u.get(this, "styleSheet")?,
            "setStyle",
            &[u.text("yellow"), style_object],
        )?;
        style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#A97E0E"))?;
        u.set(style_object, "size", Number(14.0))?;
        u.set(style_object, "alpha", Number(0.5))?;
        u.send(
            u.get(this, "styleSheet")?,
            "setStyle",
            &[u.text("dark_yellow"), style_object],
        )?;
        Ok(Undefined)
    }
}

pub mod fixed_text_dots {
    use super::*;
    pub const FIXED_TEXT_DOTS: Panel = Panel {
        name: "survarium.controls.FixedTextDots",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textField", Kind::Reference),
            Field("_text", Kind::String),
            Field("_origin_width", Kind::Number),
            Method("configUI", config_ui),
            Write("textColor", set_text_color),
            Read("text", get_text),
            Write("text", set_text),
            Method("draw", draw),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_text_color(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.set(u.get(this, "textField")?, "textColor", value)?;
        Ok(Undefined)
    }

    fn get_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_text")?, Kind::String))
    }

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        if u.equals(u.get(this, "_text")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_text", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut char_index: Value;
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.set(this, "_origin_width", u.get(this, "width")?)?;
            u.send(
                this,
                "setSize",
                &[u.get(this, "_origin_width")?, u.get(this, "height")?],
            )?;
            u.send(
                this,
                "setActualSize",
                &[u.get(this, "_origin_width")?, u.get(this, "height")?],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "update",
                &[u.get(this, "_origin_width")?, u.get(this, "height")?],
            )?;
        }
        if (u.truth(u.send(this, "isInvalid", &[u.text("data")])?))
            || (u.truth(u.send(this, "isInvalid", &[u.text("size")])?))
        {
            u.set(u.get(this, "textField")?, "text", u.get(this, "_text")?)?;
            char_index = Number(f64::from(u.int(u.path(this, &["textField", "length"])?)));

            while (u.compare(
                u.path(this, &["textField", "textWidth"])?,
                Number((u.number(u.get(this, "_origin_width")?)) - (3.0)),
                Comparison::Greater,
            )) && (u.truth(char_index))
            {
                u.iteration()?;
                u.set(
                    u.get(this, "textField")?,
                    "text",
                    u.plus(
                        u.send(
                            u.path(this, &["textField", "text"])?,
                            "substr",
                            &[Number(0.0), char_index],
                        )?,
                        u.text(".."),
                    ),
                )?;
                char_index = Number(f64::from(u.int(Number((u.number(char_index)) - 1.0))));
            }
        }
        u.base_send(this, "scaleform.clik.core.UIComponent", "draw", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_text", u.text(""))?;
        u.set(this, "_origin_width", Number(0.0))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(
            this,
            "constraints",
            u.construct(
                u.class("scaleform.clik.utils.Constraints")?,
                &[this, u.text("counterScale")],
            )?,
        )?;
        u.send(
            u.get(this, "constraints")?,
            "addElement",
            &[
                u.text("textField"),
                u.get(this, "textField")?,
                Number(f64::from(1_i32 | 2_i32)),
            ],
        )?;
        u.send(
            u.get(this, "constraints")?,
            "update",
            &[u.get(this, "width")?, u.get(this, "height")?],
        )?;
        u.set(this, "_origin_width", u.get(this, "width")?)?;
        if u.truth(u.path(this, &["textField", "text"])?) {
            u.set(this, "_text", u.path(this, &["textField", "text"])?)?;
        }
        u.set(
            u.get(this, "textField")?,
            "autoSize",
            u.get(u.class("TextFieldAutoSize")?, "NONE")?,
        )?;
        u.set(
            u.get(this, "textField")?,
            "defaultTextFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }
}

pub mod item_renderer_core {
    use super::*;
    pub const ITEM_RENDERER_CORE: Panel = Panel {
        name: "survarium.controls.ItemRendererCore",
        base: "scaleform.clik.controls.ToolTip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Write("data", set_data),
            Read("data", get_data),
            Method("updateState", update_state),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("cleanData", clean_data),
            Method("updateData", update_data),
        ],
        start: None,
        create: None,
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", value)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn update_state(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "configUI", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.ToolTip", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            if u.truth(u.get(this, "_data")?) {
                u.set(this, "visible", Flag(true))?;
                u.send(this, "updateData", &[])?;
            } else {
                u.set(this, "visible", Flag(false))?;
                u.send(this, "cleanData", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn clean_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn update_data(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }
}

pub mod list_drag_slot {
    use super::*;
    pub const LIST_DRAG_SLOT: Panel = Panel {
        name: "survarium.controls.ListDragSlot",
        base: "scaleform.clik.controls.DragSlot",
        interfaces: &["scaleform.clik.interfaces.IListItemRenderer"],
        shared: &[],
        instance: &[
            Field("_index", Kind::Uint),
            Field("_owner", Kind::Reference),
            Field("_selectable", Kind::Boolean),
            Field("_selected", Kind::Boolean),
            Field("_draggable", Kind::Boolean),
            Field("slotId", Kind::Int),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("owner", get_owner),
            Write("owner", set_owner),
            Read("selectable", get_selectable),
            Write("selectable", set_selectable),
            Read("selected", get_selected),
            Write("selected", set_selected),
            Write("disabled", set_disabled),
            Read("disabled", get_disabled),
            Read("data", get_data),
            Write("data", set_data),
            Read("index", get_index),
            Write("index", set_index),
            Method("setListData", set_list_data),
            Method("setData", set_data_2),
            Method("handleDragStartEvent", handle_drag_start_event),
            Method("updateSlot", update_slot),
            Method("updateSlotState", update_slot_state),
            Method("draw", draw),
            Method("toString", to_string),
        ],
        start: None,
        create: Some(build),
    };

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(
            this,
            "scaleform.clik.controls.DragSlot",
            "enabled",
        )?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "scaleform.clik.controls.DragSlot", "enabled", value)?;
        u.set(this, "mouseChildren", Flag(true))?;
        let state: Value =
            if u.truth(u.base_get(this, "scaleform.clik.controls.DragSlot", "enabled")?) {
                u.coerce(
                    if (u.truth(u.get(this, "_displayFocus")?))
                        || (u.truth(u.get(this, "_focused")?))
                    {
                        u.text("over")
                    } else {
                        u.text("up")
                    },
                    Kind::String,
                )
            } else {
                u.text("disabled")
            };
        u.send(this, "setState", &[state])?;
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

    fn get_selectable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_selectable")?)))
    }

    fn set_selectable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selectable", value)?;
        Ok(Undefined)
    }

    fn get_selected(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_selected")?)))
    }

    fn set_selected(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_selected", value)?;
        Ok(Undefined)
    }

    fn set_disabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "enabled", Flag(!(u.truth(value))))?;
        if u.equals(value, Flag(true)) {
            u.send(this, "setState", &[u.text("disabled")])?;
        } else {
            u.send(this, "setState", &[u.text("out")])?;
        }
        Ok(Undefined)
    }

    fn get_disabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(!(u.truth(u.get(this, "enabled")?))))
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_data")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_data", value)?;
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
        let data = Value::arg(args, 0);
        u.set(this, "data", data)?;
        Ok(Undefined)
    }

    fn handle_drag_start_event(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "setState", &[u.text("over")])?;
        Ok(Undefined)
    }

    fn update_slot(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn update_slot_state(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.DragSlot", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "updateSlot", &[])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("state")])?) {
            u.send(this, "updateSlotState", &[])?;
        }
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[ListDragSlot "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_selectable", Flag(true))?;
        u.set(this, "_draggable", Flag(true))?;
        u.base_init(this, "scaleform.clik.controls.DragSlot", &[])?;
        u.set(
            this,
            "_stateMap",
            u.record(&[
                ("up", u.list(&[u.text("up")])),
                ("locked", u.list(&[u.text("locked")])),
                ("over", u.list(&[u.text("over")])),
                ("down", u.list(&[u.text("down")])),
                ("release", u.list(&[u.text("over")])),
                ("out", u.list(&[u.text("up")])),
                ("disabled", u.list(&[u.text("disabled")])),
                ("selecting", u.list(&[u.text("over")])),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod list_item_no_focusable {
    use super::*;
    pub const LIST_ITEM_NO_FOCUSABLE: Panel = Panel {
        name: "survarium.controls.ListItemNoFocusable",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("ListItemBase", list_item_base),
            Method("configUI", config_ui),
        ],
        start: None,
        create: None,
    };

    fn list_item_base(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "configUI",
            &[],
        )?;
        u.set(this, "displayFocus", Flag(false))?;
        Ok(Undefined)
    }
}

pub mod message {
    use super::*;
    pub const MESSAGE: Panel = Panel {
        name: "survarium.controls.Message",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_backSprite", Kind::Reference),
            Field("_stage", Kind::Any),
            Field("_messages", Kind::Reference),
            Field("_instances", Kind::Reference),
            Field("_messPosX", Kind::Int),
            Field("_messPosY", Kind::Int),
            Field("_messIndex", Kind::Int),
            Field("_scaleStart", Kind::Number),
            Field("_currentRenderer", Kind::Reference),
            Field("_hideMessages", Kind::Boolean),
            Field("_scaleFactorInvalidated", Kind::Boolean),
            Field("_scaleFactor", Kind::Number),
            Field("_homeFocus", Kind::Reference),
            Field("_homeModal", Kind::Reference),
            Method("registerBackground", register_background),
            Method("close", close),
            Method("initStage", init_stage),
            Method("updateBack", update_back),
            Method("registerMessage", register_message),
            Method("hideMessages", hide_messages),
            Method("showMessages", show_messages),
            Method("addMessageToStage", add_message_to_stage),
            Method("showMessage", show_message),
            Method("onStageRender", on_stage_render),
            Method("setScaleFactor", set_scale_factor),
            Method("isAnyMessage", is_any_message),
            Method("handleClose", handle_close),
            Method("removeMessageFromStage", remove_message_from_stage),
            Method("onClick", on_click),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn register_background(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let back_class = Value::arg(args, 0);
        u.set(this, "_backSprite", u.construct(back_class, &[])?)?;
        Ok(Undefined)
    }

    fn close(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let immediately = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));

        let complete_params: Value;
        let message = u.at(u.get(this, "_instances")?, message_id)?;
        if !(u.truth(message)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(message, "closable")?)) {
            return Ok(Undefined);
        }
        u.remove(u.get(this, "_instances")?, message_id)?;
        if message == u.get(this, "_currentRenderer")? {
            u.set(this, "_currentRenderer", Null)?;
        }
        let bounds = u.send(message, "getRect", &[u.get(this, "_stage")?])?;
        let offset_x = Number(
            (u.number(u.get(bounds, "width")?))
                * (((1.0) - (u.number(u.get(this, "_scaleStart")?))) / (2.0)),
        );
        let offset_y = Number(
            (u.number(u.get(bounds, "height")?))
                * (((1.0) - (u.number(u.get(this, "_scaleStart")?))) / (2.0)),
        );
        let target_x = Number(u.number(u.plus(u.get(message, "x")?, offset_x)));
        let target_y = Number(u.number(u.plus(u.get(message, "y")?, offset_y)));
        if u.truth(immediately) {
            u.send(this, "removeMessageFromStage", &[message])?;
        } else {
            complete_params = u.list(&[message]);
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    message,
                    Number(0.1),
                    u.record(&[
                        (
                            "scale",
                            Number(
                                (u.number(u.get(this, "_scaleFactor")?))
                                    * (u.number(u.get(this, "_scaleStart")?)),
                            ),
                        ),
                        ("alpha", Number(0.0)),
                        ("x", target_x),
                        ("y", target_y),
                        ("onComplete", u.get(this, "removeMessageFromStage")?),
                        ("onCompleteParams", complete_params),
                    ]),
                ],
            )?;
        }
        u.send(this, "handleClose", &[])?;
        Ok(Undefined)
    }

    fn init_stage(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage_clip = Value::arg(args, 0);
        u.set(this, "_stage", stage_clip)?;
        u.send(
            u.path(this, &["_stage", "stage"])?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "updateBack")?,
                Flag(false),
                Number(-999.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn update_back(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut message_id: Value;
        let mut message: Value;
        let needs_update = Flag(u.truth({
            let test = u.get(this, "_scaleFactorInvalidated")?;
            if u.truth(test) {
                test
            } else {
                {
                    let test = u.get(this, "_backSprite")?;
                    if !u.truth(test) {
                        test
                    } else {
                        {
                            let test = Flag(!u.equals(
                                u.path(this, &["_backSprite", "width"])?,
                                u.path(this, &["_stage", "stage", "stageWidth"])?,
                            ));
                            if u.truth(test) {
                                test
                            } else {
                                Flag(!u.equals(
                                    u.path(this, &["_backSprite", "height"])?,
                                    u.path(this, &["_stage", "stage", "stageHeight"])?,
                                ))
                            }
                        }
                    }
                }
            }
        }));
        if !(u.truth(needs_update)) {
            return Ok(Undefined);
        }
        u.set(this, "_scaleFactorInvalidated", Flag(false))?;
        if ((u.truth(u.get(this, "_stage")?)) && (u.truth(u.get(this, "_backSprite")?)))
            && (u.truth(u.path(this, &["_backSprite", "parent"])?))
        {
            u.set(
                u.get(this, "_backSprite")?,
                "width",
                u.path(this, &["_stage", "stage", "stageWidth"])?,
            )?;
            u.set(
                u.get(this, "_backSprite")?,
                "height",
                u.path(this, &["_stage", "stage", "stageHeight"])?,
            )?;
        }
        {
            let iteration_values = u.get(this, "_instances")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                message_id = key_of;
                message = u.at(u.get(this, "_instances")?, message_id)?;
                u.set(
                    message,
                    "scaleX",
                    u.set(message, "scaleY", u.get(this, "_scaleFactor")?)?,
                )?;
                u.set(
                    message,
                    "y",
                    Number(
                        ((u.number(u.path(this, &["_stage", "stage", "stageHeight"])?)) / (2.0))
                            - ((u.number(u.get(
                                u.send(message, "getRect", &[u.get(this, "_stage")?])?,
                                "height",
                            )?)) / (2.0)),
                    ),
                )?;
                u.set(
                    message,
                    "x",
                    Number(
                        ((u.number(u.path(this, &["_stage", "stage", "stageWidth"])?)) / (2.0))
                            - ((u.number(u.get(
                                u.send(message, "getRect", &[u.get(this, "_stage")?])?,
                                "width",
                            )?)) / (2.0)),
                    ),
                )?;
            }
        }
        Ok(Undefined)
    }

    fn register_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message_type = u.coerce(Value::arg(args, 0), Kind::String);
        let message_class = Value::arg(args, 1);
        u.put(u.get(this, "_messages")?, message_type, message_class)?;
        Ok(Undefined)
    }

    fn hide_messages(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut message_id: Value;
        let mut message: Value;
        u.set(this, "_hideMessages", Flag(true))?;
        {
            let iteration_values = u.get(this, "_instances")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                message_id = key_of;
                message = u.at(u.get(this, "_instances")?, message_id)?;
                u.set(message, "visible", Flag(false))?;
            }
        }
        if (u.truth(u.get(this, "_backSprite")?))
            && (u.truth(u.path(this, &["_backSprite", "parent"])?))
        {
            u.send(
                u.get(this, "_stage")?,
                "removeChild",
                &[u.get(this, "_backSprite")?],
            )?;
        }
        Ok(Undefined)
    }

    fn show_messages(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let message_id: Value;
        let message: Value;
        u.set(this, "_hideMessages", Flag(false))?;
        if !(u.truth(u.get(this, "_currentRenderer")?)) {
            {
                let iteration_values = u.get(this, "_instances")?;
                if let Some(key_of) = u.keys(iteration_values)?.into_iter().next() {
                    u.iteration()?;
                    message_id = key_of;
                    message = u.at(u.get(this, "_instances")?, message_id)?;
                    u.set(this, "_currentRenderer", message)?;
                }
            }
        }
        if u.truth(u.get(this, "_currentRenderer")?) {
            u.send(
                u.get(this, "_stage")?,
                "addChild",
                &[u.get(this, "_backSprite")?],
            )?;
            u.send(this, "addMessageToStage", &[])?;
            u.send(this, "updateBack", &[])?;
        }
        Ok(Undefined)
    }

    fn add_message_to_stage(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let offset_x: Value;
        let offset_y: Value;

        u.set(
            u.get(this, "_currentRenderer")?,
            "scaleX",
            u.set(
                u.get(this, "_currentRenderer")?,
                "scaleY",
                u.get(this, "_scaleFactor")?,
            )?,
        )?;
        let bounds = u.send(
            u.get(this, "_currentRenderer")?,
            "getRect",
            &[u.get(this, "_stage")?],
        )?;
        let target_x = Number(f64::from(u.int(Number(
            ((u.number(u.path(this, &["_stage", "stage", "stageWidth"])?)) / (2.0))
                - ((u.number(u.get(bounds, "width")?)) / (2.0)),
        ))));
        let target_y = Number(f64::from(u.int(Number(
            ((u.number(u.path(this, &["_stage", "stage", "stageHeight"])?)) / (2.0))
                - ((u.number(u.get(bounds, "height")?)) / (2.0)),
        ))));
        if u.equals(u.path(this, &["_currentRenderer", "visible"])?, Flag(false)) {
            u.set(u.get(this, "_currentRenderer")?, "visible", Flag(true))?;
            u.set(u.get(this, "_currentRenderer")?, "alpha", Number(0.0))?;
            offset_x = Number(
                (u.number(u.get(bounds, "width")?))
                    * (((1.0) - (u.number(u.get(this, "_scaleStart")?))) / (2.0)),
            );
            offset_y = Number(
                (u.number(u.get(bounds, "height")?))
                    * (((1.0) - (u.number(u.get(this, "_scaleStart")?))) / (2.0)),
            );
            u.set(
                u.get(this, "_currentRenderer")?,
                "x",
                u.plus(target_x, offset_x),
            )?;
            u.set(
                u.get(this, "_currentRenderer")?,
                "y",
                u.plus(target_y, offset_y),
            )?;
            u.set(
                u.get(this, "_currentRenderer")?,
                "scaleX",
                u.set(
                    u.get(this, "_currentRenderer")?,
                    "scaleY",
                    Number(
                        (u.number(u.get(this, "_scaleFactor")?))
                            * (u.number(u.get(this, "_scaleStart")?)),
                    ),
                )?,
            )?;
            u.send(
                u.get(this, "_stage")?,
                "addChild",
                &[u.get(this, "_currentRenderer")?],
            )?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    u.get(this, "_currentRenderer")?,
                    Number(0.1),
                    u.record(&[
                        ("scale", u.get(this, "_scaleFactor")?),
                        ("alpha", Number(1.0)),
                        ("x", target_x),
                        ("y", target_y),
                    ]),
                ],
            )?;
        } else {
            u.set(u.get(this, "_currentRenderer")?, "x", target_x)?;
            u.set(u.get(this, "_currentRenderer")?, "y", target_y)?;
            u.set(
                u.get(this, "_currentRenderer")?,
                "scaleX",
                u.set(
                    u.get(this, "_currentRenderer")?,
                    "scaleY",
                    u.get(this, "_scaleFactor")?,
                )?,
            )?;
            u.send(
                u.get(this, "_stage")?,
                "addChild",
                &[u.get(this, "_currentRenderer")?],
            )?;
        }
        Ok(Undefined)
    }

    fn show_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message_type = u.coerce(Value::arg(args, 0), Kind::String);
        let message_data = args.get(1).copied().unwrap_or(Null);
        let force = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let message_id = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let keep_current = Flag(u.truth(args.get(4).copied().unwrap_or(Flag(false))));

        let id: Value;

        if !(u.truth(u.get(this, "_stage")?)) {
            return Ok(Undefined);
        }
        let message_class = u.at(u.get(this, "_messages")?, message_type)?;
        if u.is(Flag(!(u.truth(message_class))), u.class("Class")?) {
            return Ok(Undefined);
        }
        if u.equals(message_id, Number(0.0)) {
            id = Number(f64::from(u.int(u.get(this, "_messIndex")?) as u32));
            u.set(
                this,
                "_messIndex",
                Number((u.number(u.get(this, "_messIndex")?)) + 1.0),
            )?;
        } else {
            id = Number(f64::from(u.int(message_id) as u32));
        }
        let message = u.construct(message_class, &[])?;
        u.send(
            u.cast(message, u.class("survarium.messages.MessageBase")?),
            "setMessageData",
            &[id, message_data],
        )?;
        u.set(
            message,
            "name",
            u.plus(u.text("message_"), u.string(u.get(this, "_messIndex")?)),
        )?;
        if ((u.equals(message_type, u.text("noclose")))
            || (u.equals(message_type, u.text("debug"))))
            || (u.equals(message_type, u.text("ok")))
        {
            u.set(message, "text", message_data)?;
        }
        if u.equals(u.send(this, "isAnyMessage", &[])?, Number(-1.0)) {
            u.set(
                this,
                "_homeFocus",
                u.send(u.class("scaleform.gfx.FocusManager")?, "getFocus", &[])?,
            )?;
            u.set(
                this,
                "_homeModal",
                u.send(u.class("scaleform.gfx.FocusManager")?, "getModalClip", &[])?,
            )?;
        }
        u.put(u.get(this, "_instances")?, id, message)?;
        if ((u.truth(u.get(this, "_currentRenderer")?)) || (u.truth(u.get(this, "_hideMessages")?)))
            && (u.equals(force, Flag(false)))
        {
            return Ok(message);
        }
        if u.truth(u.get(this, "_backSprite")?) {
            u.send(
                u.get(this, "_stage")?,
                "addChild",
                &[u.get(this, "_backSprite")?],
            )?;
        }
        if (u.truth(u.get(this, "_currentRenderer")?)) && (!(u.truth(keep_current))) {
            u.set(u.get(this, "_currentRenderer")?, "visible", Flag(false))?;
        }
        u.set(u.get(this, "_stage")?, "tabEnabled", Flag(false))?;
        u.send(
            u.get(this, "_stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onStageRender")?,
            ],
        )?;
        u.set(
            this,
            "_currentRenderer",
            u.cast(message, u.class("survarium.messages.MessageBase")?),
        )?;
        u.send(this, "addMessageToStage", &[])?;
        u.send(this, "updateBack", &[])?;
        Ok(message)
    }

    fn on_stage_render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onStageRender")?,
            ],
        )?;
        let renderer = u.get(this, "_currentRenderer")?;
        u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "setFocus",
            &[renderer],
        )?;
        u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "setModalClip",
            &[renderer],
        )?;
        Ok(Undefined)
    }

    fn set_scale_factor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scale_factor = Number(u.number(Value::arg(args, 0)));
        if u.equals(u.get(this, "_scaleFactor")?, scale_factor) {
            return Ok(Undefined);
        }
        u.set(this, "_scaleFactor", scale_factor)?;
        u.set(this, "_scaleFactorInvalidated", Flag(true))?;
        Ok(Undefined)
    }

    fn is_any_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let message_id: Value;
        if u.truth(u.get(this, "_currentRenderer")?) {
            return Ok(Number(f64::from(u.int(u.send(
                u.get(this, "_currentRenderer")?,
                "getMessageId",
                &[],
            )?))));
        }
        {
            let iteration_values = u.get(this, "_instances")?;
            if let Some(key_of) = u.keys(iteration_values)?.into_iter().next() {
                u.iteration()?;
                message_id = key_of;
                return Ok(Number(f64::from(u.int(message_id))));
            }
        }
        Ok(Number(f64::from(u.int(Number(-1.0)))))
    }

    fn handle_close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let next_id: Value;

        let next_message: Value;
        if u.truth(u.get(this, "_stage")?) {
            next_id = Number(f64::from(u.int(u.send(this, "isAnyMessage", &[])?)));
            if (u.equals(next_id, Number(-1.0))) || (u.truth(u.get(this, "_hideMessages")?)) {
                _ = u.get(this, "_backSprite")?;
                u.send(
                    u.get(this, "_stage")?,
                    "removeChild",
                    &[u.get(this, "_backSprite")?],
                )?;
                u.set(this, "_currentRenderer", Null)?;
                u.send(
                    u.class("scaleform.gfx.FocusManager")?,
                    "setModalClip",
                    &[
                        if (u.get(this, "_homeModal")?.missing())
                            || (u.truth(u.path(this, &["_homeModal", "stage"])?))
                        {
                            u.get(this, "_homeModal")?
                        } else {
                            u.get(this, "_stage")?
                        },
                    ],
                )?;
                u.send(
                    u.class("scaleform.gfx.FocusManager")?,
                    "setFocus",
                    &[
                        if (u.truth(u.get(this, "_homeFocus")?))
                            && (u.truth(u.path(this, &["_homeFocus", "stage"])?))
                        {
                            u.get(this, "_homeFocus")?
                        } else {
                            u.get(this, "_stage")?
                        },
                    ],
                )?;
                if u.equals(next_id, Number(-1.0)) {
                    u.set(this, "_homeFocus", Null)?;
                    u.set(this, "_homeModal", Null)?;
                }
            } else {
                next_message = u.at(u.get(this, "_instances")?, next_id)?;
                u.set(this, "_currentRenderer", next_message)?;
                u.send(this, "addMessageToStage", &[])?;
                u.send(
                    u.class("scaleform.gfx.FocusManager")?,
                    "setFocus",
                    &[next_message],
                )?;
                u.send(
                    u.class("scaleform.gfx.FocusManager")?,
                    "setModalClip",
                    &[next_message],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn remove_message_from_stage(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = args.first().copied().unwrap_or(Null);

        let message = u.cast(target, u.class("survarium.messages.MessageBase")?);
        if ((u.truth(message)) && (u.truth(u.get(this, "_stage")?)))
            && (u.truth(u.send(u.get(this, "_stage")?, "contains", &[message])?))
        {
            u.send(u.get(this, "_stage")?, "removeChild", &[message])?;
        }
        Ok(Undefined)
    }

    fn on_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message_id = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(this, "close", &[message_id])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_messages", u.construct(u.class("Object")?, &[])?)?;
        u.set(
            this,
            "_instances",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(this, "_scaleStart", Number(0.9))?;
        u.set(this, "_scaleFactor", Number(1.0))?;
        Ok(Undefined)
    }
}

pub mod numeric_stepper_srv {
    use super::*;
    pub const NUMERIC_STEPPER_SRV: Panel = Panel {
        name: "survarium.controls.NumericStepperSrv",
        base: "scaleform.clik.controls.NumericStepper",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_editable", Kind::Boolean),
            Write("maximum", set_maximum),
            Read("editable", get_editable),
            Write("editable", set_editable),
            Write("value", set_value),
            Method("configUI", config_ui),
            Method("handleInput", handle_input),
            Method("updateAfterStateChange", update_after_state_change),
            Method("onTextFocusOut", on_text_focus_out),
            Method("onTextInput", on_text_input),
            Method("updateLabel", update_label),
            Method("checkInputKeyForSubmit", check_input_key_for_submit),
            Method("lockValue", lock_value),
        ],
        start: None,
        create: None,
    };

    fn set_maximum(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(this, "_maximum", value)?;
        Ok(Undefined)
    }

    fn get_editable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_editable")?)))
    }

    fn set_editable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_editable")?) {
            return Ok(Undefined);
        }
        u.set(this, "_editable", value)?;
        u.set(
            u.get(this, "textField")?,
            "type",
            if u.truth(value) {
                u.get(u.class("TextFieldType")?, "INPUT")?
            } else {
                u.get(u.class("TextFieldType")?, "DYNAMIC")?
            },
        )?;
        u.set(
            u.get(this, "textField")?,
            "tabEnabled",
            u.set(u.get(this, "textField")?, "mouseEnabled", value)?,
        )?;
        if u.truth(value) {
            u.set(u.get(this, "textField")?, "maxChars", Number(4.0))?;
            u.set(u.get(this, "textField")?, "restrict", u.text("0-9"))?;
            u.send(
                u.get(this, "textField")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "onTextInput")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "textField")?,
                "addEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                    u.get(this, "onTextFocusOut")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        } else {
            u.send(
                u.get(this, "textField")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "onTextInput")?,
                ],
            )?;
            u.send(
                u.get(this, "textField")?,
                "removeEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                    u.get(this, "onTextFocusOut")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn set_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut v = Number(u.number(Value::arg(args, 0)));

        v = Number(u.number(u.send(this, "lockValue", &[v])?));
        if u.equals(v, u.get(this, "_value")?) {
            return Ok(Undefined);
        }
        let previous_value = Number(u.number(u.get(this, "_value")?));
        u.set(this, "_value", v)?;
        if u.truth(u.get(this, "initialized")?) {
            u.send(
                this,
                "dispatchEventAndSound",
                &[u.construct(
                    u.class("scaleform.clik.events.IndexEvent")?,
                    &[
                        u.text("clikIndexChange"),
                        Flag(true),
                        Flag(false),
                        u.get(this, "value")?,
                        previous_value,
                        Null,
                    ],
                )?],
            )?;
        }
        u.send(this, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.NumericStepper",
            "configUI",
            &[],
        )?;
        u.set(
            u.get(this, "textField")?,
            "tabEnabled",
            u.set(
                u.get(this, "textField")?,
                "mouseEnabled",
                u.get(this, "_editable")?,
            )?,
        )?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (!u.equals(
            u.path(this, &["textField", "selectionBeginIndex"])?,
            Number(0.0),
        )) && (!u.equals(
            u.path(this, &["textField", "selectionEndIndex"])?,
            Number(0.0),
        )) {
            return Ok(Undefined);
        }
        u.base_send(
            this,
            "scaleform.clik.controls.NumericStepper",
            "handleInput",
            &[event],
        )?;
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.NumericStepper",
            "updateAfterStateChange",
            &[],
        )?;
        u.set(
            u.get(this, "textField")?,
            "tabEnabled",
            u.set(
                u.get(this, "textField")?,
                "mouseEnabled",
                u.get(this, "_editable")?,
            )?,
        )?;
        if u.truth(u.get(this, "_editable")?) {
            u.set(u.get(this, "textField")?, "maxChars", Number(4.0))?;
            u.set(u.get(this, "textField")?, "restrict", u.text("0-9"))?;
            if !(u.truth(u.send(
                u.get(this, "textField")?,
                "hasEventListener",
                &[u.get(u.class("Event")?, "CHANGE")?],
            )?)) {
                u.send(
                    u.get(this, "textField")?,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "CHANGE")?,
                        u.get(this, "onTextInput")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
                u.send(
                    u.get(this, "textField")?,
                    "addEventListener",
                    &[
                        u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                        u.get(this, "onTextFocusOut")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            }
        } else if u.truth(u.send(
            u.get(this, "textField")?,
            "hasEventListener",
            &[u.get(u.class("Event")?, "CHANGE")?],
        )?) {
            u.send(
                u.get(this, "textField")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "CHANGE")?,
                    u.get(this, "onTextInput")?,
                ],
            )?;
            u.send(
                u.get(this, "textField")?,
                "removeEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                    u.get(this, "onTextFocusOut")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_text_focus_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "updateLabel", &[])?;
        Ok(Undefined)
    }

    fn on_text_input(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "value",
            Number(f64::from(u.int(u.path(this, &["textField", "text"])?))),
        )?;
        Ok(Undefined)
    }

    fn update_label(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!u.equals(
            u.path(this, &["textField", "selectionBeginIndex"])?,
            Number(0.0),
        )) && (!u.equals(
            u.path(this, &["textField", "selectionEndIndex"])?,
            Number(0.0),
        )) {
            return Ok(Undefined);
        }
        let mut label = u.coerce(
            u.send(u.get(this, "_value")?, "toString", &[])?,
            Kind::String,
        );
        if !u.get(this, "_labelFunction")?.missing() {
            label = u.coerce(
                u.send(this, "_labelFunction", &[u.get(this, "_value")?])?,
                Kind::String,
            );
        }
        u.set(u.get(this, "textField")?, "text", label)?;
        Ok(Undefined)
    }

    fn check_input_key_for_submit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(
            u.get(event, "keyCode")?,
            u.get(u.class("Keyboard")?, "ENTER")?,
        ) {
            u.send(event, "stopImmediatePropagation", &[])?;
            u.set(
                this,
                "value",
                Number(f64::from(u.int(u.path(this, &["textField", "text"])?))),
            )?;
        }
        Ok(Undefined)
    }

    fn lock_value(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let new_val = Number(u.number(u.send(
            u.class("Math")?,
            "max",
            &[
                u.get(this, "_minimum")?,
                u.send(
                    u.class("Math")?,
                    "min",
                    &[
                        u.get(this, "_maximum")?,
                        Number(
                            (u.number(u.get(this, "stepSize")?))
                                * (u.number(u.send(
                                    u.class("Math")?,
                                    "round",
                                    &[Number(
                                        (u.number(value)) / (u.number(u.get(this, "stepSize")?)),
                                    )],
                                )?)),
                        ),
                    ],
                )?,
            ],
        )?));
        Ok(Number(u.number(new_val)))
    }
}

pub mod research_alert {
    use super::*;
    pub const RESEARCH_ALERT: Panel = Panel {
        name: "survarium.controls.ResearchAlert",
        base: "Sprite",
        interfaces: &[],
        shared: &[
            Field("NONE", Kind::Uint),
            Field("CONTESTED", Kind::Uint),
            Field("ENEMY_CAPTURE", Kind::Uint),
            Field("PULSE_MS", Kind::Uint),
            Method("forCapture", for_capture),
        ],
        instance: &[
            Field("_state", Kind::Uint),
            Field("_started", Kind::Uint),
            Field("_swords", Kind::Reference),
            Field("_warning", Kind::Reference),
            Field("_bitmap", Kind::Reference),
            Read("state", get_state),
            Method("setState", set_state),
            Method("onFrame", on_frame),
            Method("onRemoved", on_removed),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn for_capture(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let own_team = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let advancing = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let left = Number(u.number(Value::arg(args, 2)));
        let contested = Flag(u.truth(Value::arg(args, 3)));
        if u.truth(contested) {
            return Ok(Number(f64::from(u.int(u.get(this, "CONTESTED")?) as u32)));
        }
        Ok(Number(f64::from(u.int(
            if (((u.compare(own_team, Number(2.0), Comparison::Less))
                && (u.compare(advancing, Number(2.0), Comparison::Less)))
                && (!u.equals(advancing, own_team)))
                && (u.compare(left, Number(0.0), Comparison::Greater))
            {
                u.get(this, "ENEMY_CAPTURE")?
            } else {
                u.get(this, "NONE")?
            },
        ) as u32)))
    }

    fn get_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_state")?) as u32)))
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if u.equals(value, u.get(this, "_state")?) {
            return Ok(Undefined);
        }
        u.set(this, "_state", value)?;
        u.set(
            this,
            "visible",
            Flag(!u.equals(
                value,
                u.get(u.class("survarium.controls.ResearchAlert")?, "NONE")?,
            )),
        )?;
        u.set(this, "alpha", Number(1.0))?;
        if u.equals(
            value,
            u.get(u.class("survarium.controls.ResearchAlert")?, "NONE")?,
        ) {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "onFrame")?,
                ],
            )?;
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "_bitmap")?,
            "bitmapData",
            if u.equals(
                value,
                u.get(u.class("survarium.controls.ResearchAlert")?, "CONTESTED")?,
            ) {
                u.get(this, "_swords")?
            } else {
                u.get(this, "_warning")?
            },
        )?;
        u.set(
            this,
            "_started",
            Number(f64::from(u.int(u.builtin(Builtin::Time, &[])?) as u32)),
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "onFrame")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_frame(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let elapsed = Number(f64::from(u.int(Number(f64::from(u.int(Number(
            (f64::from(u.int(u.builtin(Builtin::Time, &[])?) as u32))
                - (u.number(u.get(this, "_started")?)),
        )) as u32))) as u32));
        u.set(
            this,
            "alpha",
            u.send(
                u.class("Math")?,
                "abs",
                &[Number(
                    (1.0)
                        - ((((u.number(elapsed))
                            % (u.number(u.get(
                                u.class("survarium.controls.ResearchAlert")?,
                                "PULSE_MS",
                            )?)))
                            / (u.number(u.get(
                                u.class("survarium.controls.ResearchAlert")?,
                                "PULSE_MS",
                            )?)))
                            * (2.0)),
                )],
            )?,
        )?;
        Ok(Undefined)
    }

    fn on_removed(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "setState",
            &[u.get(u.class("survarium.controls.ResearchAlert")?, "NONE")?],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CONTESTED", Number(1.0))?;
        u.set(this, "ENEMY_CAPTURE", Number(2.0))?;
        u.set(this, "PULSE_MS", Number(2000.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_state",
            u.get(u.class("survarium.controls.ResearchAlert")?, "NONE")?,
        )?;
        u.set(
            this,
            "_swords",
            u.construct(u.class("ResearchSwords")?, &[])?,
        )?;
        u.set(
            this,
            "_warning",
            u.construct(u.class("ResearchWarning")?, &[])?,
        )?;
        u.base_init(this, "Sprite", &[])?;
        u.set(this, "mouseEnabled", Flag(false))?;
        u.set(this, "mouseChildren", Flag(false))?;
        u.set(
            this,
            "_bitmap",
            u.construct(u.class("Bitmap")?, &[u.get(this, "_swords")?])?,
        )?;
        u.set(u.get(this, "_bitmap")?, "smoothing", Flag(true))?;
        u.send(this, "addChild", &[u.get(this, "_bitmap")?])?;
        u.set(this, "visible", Flag(false))?;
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

pub mod slider_track {
    use super::*;
    pub const SLIDER_TRACK: Panel = Panel {
        name: "survarium.controls.SliderTrack",
        base: "scaleform.clik.controls.Slider",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("trackValue", Kind::Reference),
            Method("updateThumb", update_thumb),
        ],
        start: None,
        create: None,
    };

    fn update_thumb(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Slider", "updateThumb", &[])?;
        u.set(
            u.get(this, "trackValue")?,
            "width",
            if u.truth(u.get(this, "maximum")?) {
                Number(
                    (((u.number(u.get(this, "_width")?))
                        - (u.number(u.get(this, "offsetRight")?)))
                        - (u.number(u.get(this, "offsetLeft")?)))
                        * (((u.number(u.get(this, "value")?))
                            - (u.number(u.get(this, "minimum")?)))
                            / ((u.number(u.get(this, "maximum")?))
                                - (u.number(u.get(this, "minimum")?)))),
                )
            } else {
                Number(0.0)
            },
        )?;
        Ok(Undefined)
    }
}

pub mod srv_label {
    use super::*;
    pub const SRV_LABEL: Panel = Panel {
        name: "survarium.controls.SrvLabel",
        base: "scaleform.clik.controls.Label",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("configUI", config_ui),
            Method("calculateHeight", calculate_height),
            Method("alignForAutoSize", align_for_auto_size),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Label", "configUI", &[])?;
        u.set(
            u.get(this, "textField")?,
            "defaultTextFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn calculate_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut element = Null;
        if (u.get(this, "constraints")?.missing()) || (u.get(this, "textField")?.missing()) {
            return Ok(Number(u.number(u.get(this, "actualHeight")?)));
        }
        if !(u.truth(u.get(this, "constraintsDisabled")?)) {
            element = u.send(
                u.get(this, "constraints")?,
                "getElement",
                &[u.text("textField")],
            )?;
        }
        let h = Number(u.number(u.send(
            u.class("Math")?,
            "ceil",
            &[u.add(&[
                u.path(this, &["textField", "textHeight"])?,
                u.get(element, "top")?,
                u.get(element, "bottom")?,
                Number(5.0),
            ])],
        )?));
        Ok(Number(u.number(h)))
    }

    fn align_for_auto_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.Label",
            "alignForAutoSize",
            &[],
        )?;
        u.set(this, "_height", u.send(this, "calculateHeight", &[])?)?;
        Ok(Undefined)
    }
}

pub mod srv_text_input {
    use super::*;
    pub const SRV_TEXT_INPUT: Panel = Panel {
        name: "survarium.controls.SrvTextInput",
        base: "scaleform.clik.controls.TextInput",
        interfaces: &[],
        shared: &[Field("RESET_TEXT", Kind::String)],
        instance: &[
            Field("_last_input", Kind::Int),
            Method("configUI", config_ui),
            Method("updateText", update_text),
            Method("play_input_sound", play_input_sound),
            Method("playSound", play_sound),
        ],
        start: Some(init_shared),
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.TextInput", "configUI", &[])?;
        u.send(
            u.get(this, "textField")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "play_input_sound")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "textField")?,
            "addEventListener",
            &[
                u.get(u.class("TextEvent")?, "TEXT_INPUT")?,
                u.get(this, "play_input_sound")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "textField")?,
            "addEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
                u.get(this, "play_input_sound")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.get(this, "_focused")?)) && (u.truth(u.get(this, "_usingDefaultTextFormat")?))
        {
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.get(this, "_textFormat")?,
            )?;
            u.set(this, "_usingDefaultTextFormat", Flag(false))?;
            if (u.truth(u.get(this, "_displayAsPassword")?))
                && (!(u.truth(u.path(this, &["textField", "displayAsPassword"])?)))
            {
                u.set(u.get(this, "textField")?, "displayAsPassword", Flag(true))?;
            }
        }
        if !u.equals(u.get(this, "_text")?, u.text("")) {
            if u.truth(u.get(this, "_isHtml")?) {
                u.set(u.get(this, "textField")?, "htmlText", u.get(this, "_text")?)?;
            } else {
                u.set(u.get(this, "textField")?, "text", u.get(this, "_text")?)?;
            }
        } else {
            u.set(u.get(this, "textField")?, "text", u.text(""))?;
            if (!(u.truth(u.get(this, "_focused")?)))
                && (!u.equals(u.get(this, "_defaultText")?, u.text("")))
            {
                if u.truth(u.get(this, "_displayAsPassword")?) {
                    u.set(u.get(this, "textField")?, "displayAsPassword", Flag(false))?;
                }
                u.set(
                    u.get(this, "textField")?,
                    "text",
                    u.get(this, "_defaultText")?,
                )?;
                u.send(
                    this,
                    "dispatchEvent",
                    &[u.construct(
                        u.class("Event")?,
                        &[u.get(u.class("survarium.controls.SrvTextInput")?, "RESET_TEXT")?],
                    )?],
                )?;
                u.set(this, "_usingDefaultTextFormat", Flag(true))?;
                if !u.get(this, "defaultTextFormat")?.missing() {
                    u.send(
                        u.get(this, "textField")?,
                        "setTextFormat",
                        &[u.get(this, "defaultTextFormat")?],
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn play_input_sound(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let key_event: Value;
        if u.equals(
            u.get(event, "type")?,
            u.get(u.class("TextEvent")?, "TEXT_INPUT")?,
        ) {
            u.set(
                this,
                "_last_input",
                u.path(this, &["textField", "caretIndex"])?,
            )?;
        } else if u.equals(u.get(event, "type")?, u.get(u.class("Event")?, "CHANGE")?) {
            if !u.equals(
                u.get(this, "_last_input")?,
                u.path(this, &["textField", "caretIndex"])?,
            ) {
                u.send(this, "playSound", &[])?;
            }
            u.set(
                this,
                "_last_input",
                u.path(this, &["textField", "caretIndex"])?,
            )?;
        } else if u.equals(
            u.get(event, "type")?,
            u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
        ) {
            key_event = u.cast(event, u.class("KeyboardEvent")?);
            if (u.equals(
                u.get(key_event, "keyCode")?,
                u.get(u.class("Keyboard")?, "DELETE")?,
            )) && (u.compare(
                u.path(this, &["textField", "caretIndex"])?,
                Number((u.number(u.path(this, &["textField", "length"])?)) - (1.0)),
                Comparison::LessEqual,
            )) {
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("sound_play"), Number(8.0)],
                )?;
                u.set(
                    this,
                    "_last_input",
                    u.path(this, &["textField", "caretIndex"])?,
                )?;
            } else if (u.equals(
                u.get(key_event, "keyCode")?,
                u.get(u.class("Keyboard")?, "BACKSPACE")?,
            )) && (u.compare(
                u.path(this, &["textField", "caretIndex"])?,
                Number(1.0),
                Comparison::GreaterEqual,
            )) {
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("sound_play"), Number(8.0)],
                )?;
                u.set(
                    this,
                    "_last_input",
                    Number((u.number(u.path(this, &["textField", "caretIndex"])?)) - (1.0)),
                )?;
            } else if ((u.equals(
                u.get(key_event, "keyCode")?,
                u.get(u.class("Keyboard")?, "LEFT")?,
            )) || (u.equals(
                u.get(key_event, "keyCode")?,
                u.get(u.class("Keyboard")?, "HOME")?,
            ))) && (u.compare(
                u.path(this, &["textField", "caretIndex"])?,
                Number(1.0),
                Comparison::GreaterEqual,
            )) || (((u.equals(
                u.get(key_event, "keyCode")?,
                u.get(u.class("Keyboard")?, "RIGHT")?,
            )) || (u.equals(
                u.get(key_event, "keyCode")?,
                u.get(u.class("Keyboard")?, "END")?,
            ))) && (u.compare(
                u.path(this, &["textField", "caretIndex"])?,
                Number((u.number(u.path(this, &["textField", "length"])?)) - (1.0)),
                Comparison::LessEqual,
            ))) {
                u.send(this, "playSound", &[])?;
            }
        } else {
            u.send(this, "playSound", &[])?;
        }
        Ok(Undefined)
    }

    fn play_sound(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(4.0)],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RESET_TEXT", u.text("resetText"))?;
        Ok(Undefined)
    }
}

pub mod tiled_sprite {
    use super::*;
    pub const TILED_SPRITE: Panel = Panel {
        name: "survarium.controls.TiledSprite",
        base: "Sprite",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_tile", Kind::Reference),
            Write("tooltipRendererName", set_tooltip_renderer_name),
            Write("width", set_width),
            Write("height", set_height),
            Method("setTile", set_tile),
            Method("redraw", redraw),
        ],
        start: None,
        create: None,
    };

    fn set_tooltip_renderer_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        if u.equals(value, u.text("")) {
            return Ok(Undefined);
        }
        let tile_class = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
        if !tile_class.missing() {
            u.send(this, "setTile", &[u.construct(tile_class, &[])?])?;
        }
        Ok(Undefined)
    }

    fn set_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "Sprite", "width", value)?;
        u.send(this, "redraw", &[])?;
        Ok(Undefined)
    }

    fn set_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "Sprite", "height", value)?;
        u.send(this, "redraw", &[])?;
        Ok(Undefined)
    }

    fn set_tile(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tile = Value::arg(args, 0);
        u.set(this, "_tile", tile)?;
        u.send(this, "redraw", &[])?;
        Ok(Undefined)
    }

    fn redraw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let g: Value;
        let matrix: Value;
        if u.truth(u.get(this, "_tile")?) {
            g = u.get(this, "graphics")?;
            u.send(g, "clear", &[])?;
            matrix = u.construct(u.class("Matrix")?, &[])?;
            u.send(
                matrix,
                "scale",
                &[
                    Number((100.0) / (u.number(u.get(this, "width")?))),
                    Number((100.0) / (u.number(u.get(this, "height")?))),
                ],
            )?;
            u.send(
                g,
                "beginBitmapFill",
                &[u.get(this, "_tile")?, matrix, Flag(true), Flag(true)],
            )?;
            u.send(
                g,
                "drawRect",
                &[Number(0.0), Number(0.0), Number(100.0), Number(100.0)],
            )?;
            u.send(g, "endFill", &[])?;
        }
        Ok(Undefined)
    }
}

pub mod unfocused_check_box {
    use super::*;
    pub const UNFOCUSED_CHECK_BOX: Panel = Panel {
        name: "survarium.controls.UnfocusedCheckBox",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("configUI", config_ui),
            Method("initialize", initialize),
            Method("handleMouseRollOver", handle_mouse_roll_over),
            Method("handleMouseRelease", handle_mouse_release),
            Read("autoRepeat", get_auto_repeat),
            Write("autoRepeat", set_auto_repeat),
            Read("toggle", get_toggle),
            Write("toggle", set_toggle),
            Method("toString", to_string),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "configUI", &[])?;
        u.set(this, "preventAutosizing", Flag(true))?;
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonClick", "initialize", &[])?;
        u.set(this, "_toggle", Flag(true))?;
        Ok(Undefined)
    }

    fn handle_mouse_roll_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.base_send(
            this,
            "survarium.buttons.ButtonClick",
            "handleMouseRollOver",
            &[event],
        )?;
        if u.truth(u.get(this, "enabled")?) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("sound_play"), Number(1.0)],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_release(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.base_send(
            this,
            "survarium.buttons.ButtonClick",
            "handleMouseRelease",
            &[event],
        )?;
        if u.truth(u.get(this, "enabled")?) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("sound_play"), Number(0.0)],
            )?;
        }
        Ok(Undefined)
    }

    fn get_auto_repeat(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn set_auto_repeat(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_toggle(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(true))
    }

    fn set_toggle(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[u.text("[CLIK CheckBox "), u.get(this, "name")?, u.text("]")]),
            Kind::String,
        ))
    }
}
