use super::*;

pub mod button_bar_event {
    use super::*;
    pub const BUTTON_BAR_EVENT: Panel = Panel {
        name: "scaleform.clik.events.ButtonBarEvent",
        base: "Event",
        interfaces: &[],
        shared: &[Field("BUTTON_SELECT", Kind::String)],
        instance: &[
            Field("index", Kind::Int),
            Field("renderer", Kind::Reference),
            Method("clone", clone),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("scaleform.clik.events.ButtonBarEvent")?,
            &[
                u.get(this, "type")?,
                u.get(this, "bubbles")?,
                u.get(this, "cancelable")?,
                u.get(this, "index")?,
                u.get(this, "renderer")?,
            ],
        )
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                this,
                "formatToString",
                &[
                    u.text("ButtonBarEvent"),
                    u.text("type"),
                    u.text("bubbles"),
                    u.text("cancelable"),
                    u.text("index"),
                    u.text("renderer"),
                ],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "BUTTON_SELECT", u.text("buttonSelect"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let bubbles = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let cancelable = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(true))));
        let index = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(-1.0))),
        ));
        let renderer = args.get(4).copied().unwrap_or(Null);
        u.set(this, "index", Number(-1.0))?;
        u.base_init(this, "Event", &[type_, bubbles, cancelable])?;
        u.set(this, "index", index)?;
        u.set(this, "renderer", renderer)?;
        Ok(Undefined)
    }
}

pub mod button_event {
    use super::*;
    pub const BUTTON_EVENT: Panel = Panel {
        name: "scaleform.clik.events.ButtonEvent",
        base: "Event",
        interfaces: &[],
        shared: &[
            Field("PRESS", Kind::String),
            Field("CLICK", Kind::String),
            Field("DRAG_OVER", Kind::String),
            Field("DRAG_OUT", Kind::String),
            Field("RELEASE_OUTSIDE", Kind::String),
        ],
        instance: &[
            Field("controllerIdx", Kind::Uint),
            Field("buttonIdx", Kind::Uint),
            Field("isKeyboard", Kind::Boolean),
            Field("isRepeat", Kind::Boolean),
            Method("clone", clone),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("scaleform.clik.events.ButtonEvent")?,
            &[
                u.get(this, "type")?,
                u.get(this, "bubbles")?,
                u.get(this, "cancelable")?,
                u.get(this, "controllerIdx")?,
                u.get(this, "buttonIdx")?,
                u.get(this, "isKeyboard")?,
                u.get(this, "isRepeat")?,
            ],
        )
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                this,
                "formatToString",
                &[
                    u.text("ButtonEvent"),
                    u.text("type"),
                    u.text("bubbles"),
                    u.text("cancelable"),
                    u.text("controllerIdx"),
                    u.text("buttonIdx"),
                    u.text("isKeyboard"),
                    u.text("isRepeat"),
                ],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PRESS", u.text("buttonPress"))?;
        u.set(this, "CLICK", u.text("buttonClick"))?;
        u.set(this, "DRAG_OVER", u.text("dragOver"))?;
        u.set(this, "DRAG_OUT", u.text("dragOut"))?;
        u.set(this, "RELEASE_OUTSIDE", u.text("releaseOutside"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let bubbles = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        let cancelable = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let controller_idx = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let button_idx = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let is_keyboard = Flag(u.truth(args.get(5).copied().unwrap_or(Flag(false))));
        let is_repeat = Flag(u.truth(args.get(6).copied().unwrap_or(Flag(false))));
        u.base_init(this, "Event", &[type_, bubbles, cancelable])?;
        u.set(this, "controllerIdx", controller_idx)?;
        u.set(this, "buttonIdx", button_idx)?;
        u.set(this, "isKeyboard", is_keyboard)?;
        u.set(this, "isRepeat", is_repeat)?;
        Ok(Undefined)
    }
}

pub mod component_event {
    use super::*;
    pub const COMPONENT_EVENT: Panel = Panel {
        name: "scaleform.clik.events.ComponentEvent",
        base: "Event",
        interfaces: &[],
        shared: &[
            Field("STATE_CHANGE", Kind::String),
            Field("SHOW", Kind::String),
            Field("HIDE", Kind::String),
        ],
        instance: &[],
        start: Some(init_shared),
        create: Some(build),
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "STATE_CHANGE", u.text("stateChange"))?;
        u.set(this, "SHOW", u.text("show"))?;
        u.set(this, "HIDE", u.text("hide"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let bubbles = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let cancelable = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(true))));
        u.base_init(this, "Event", &[type_, bubbles, cancelable])?;
        Ok(Undefined)
    }
}

pub mod drag_event {
    use super::*;
    pub const DRAG_EVENT: Panel = Panel {
        name: "scaleform.clik.events.DragEvent",
        base: "Event",
        interfaces: &[],
        shared: &[
            Field("DROP", Kind::String),
            Field("DRAG_START", Kind::String),
            Field("DRAG_END", Kind::String),
        ],
        instance: &[
            Field("dragData", Kind::Reference),
            Field("dragTarget", Kind::Reference),
            Field("dropTarget", Kind::Reference),
            Field("dragSprite", Kind::Reference),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK DragEvent data:"),
                u.get(this, "dragData")?,
                u.text(" source: "),
                u.get(this, "dragTarget")?,
                u.text(" target: "),
                u.get(this, "dropTarget")?,
                u.text(" sprite: "),
                u.get(this, "dragSprite")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "DROP", u.text("drop"))?;
        u.set(this, "DRAG_START", u.text("dragStart"))?;
        u.set(this, "DRAG_END", u.text("dragEnd"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let data = Value::arg(args, 1);
        let drag = Value::arg(args, 2);
        let drop = Value::arg(args, 3);
        let sprite = Value::arg(args, 4);
        let bubbles = Flag(u.truth(args.get(5).copied().unwrap_or(Flag(true))));
        let cancelable = Flag(u.truth(args.get(6).copied().unwrap_or(Flag(true))));
        u.set(this, "dragData", data)?;
        u.set(this, "dragTarget", drag)?;
        u.set(this, "dropTarget", drop)?;
        u.set(this, "dragSprite", sprite)?;
        u.base_init(this, "Event", &[type_, bubbles, cancelable])?;
        Ok(Undefined)
    }
}

pub mod focus_handler_event {
    use super::*;
    pub const FOCUS_HANDLER_EVENT: Panel = Panel {
        name: "scaleform.clik.events.FocusHandlerEvent",
        base: "Event",
        interfaces: &[],
        shared: &[
            Field("FOCUS_IN", Kind::String),
            Field("FOCUS_OUT", Kind::String),
        ],
        instance: &[
            Field("controllerIdx", Kind::Uint),
            Method("clone", clone),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("scaleform.clik.events.FocusHandlerEvent")?,
            &[
                u.get(this, "type")?,
                u.get(this, "bubbles")?,
                u.get(this, "cancelable")?,
                u.get(this, "controllerIdx")?,
            ],
        )
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                this,
                "formatToString",
                &[
                    u.text("FocusHandlerEvent"),
                    u.text("type"),
                    u.text("bubbles"),
                    u.text("cancelable"),
                    u.text("controllerIdx"),
                ],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "FOCUS_IN", u.text("CLIK_focusIn"))?;
        u.set(this, "FOCUS_OUT", u.text("CLIK_focusOut"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let bubbles = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));
        let cancelable = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let controller_idx = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(0.0))) as u32,
        ));
        u.base_init(this, "Event", &[type_, bubbles, cancelable])?;
        u.set(this, "controllerIdx", controller_idx)?;
        Ok(Undefined)
    }
}

pub mod index_event {
    use super::*;
    pub const INDEX_EVENT: Panel = Panel {
        name: "scaleform.clik.events.IndexEvent",
        base: "Event",
        interfaces: &[],
        shared: &[Field("INDEX_CHANGE", Kind::String)],
        instance: &[
            Field("index", Kind::Int),
            Field("lastIndex", Kind::Int),
            Field("data", Kind::Reference),
            Method("clone", clone),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("scaleform.clik.events.IndexEvent")?,
            &[
                u.get(this, "type")?,
                u.get(this, "bubbles")?,
                u.get(this, "cancelable")?,
                u.get(this, "index")?,
                u.get(this, "lastIndex")?,
                u.get(this, "data")?,
            ],
        )
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                this,
                "formatToString",
                &[
                    u.text("IndexEvent"),
                    u.text("type"),
                    u.text("bubbles"),
                    u.text("cancelable"),
                    u.text("index"),
                    u.text("lastIndex"),
                    u.text("data"),
                ],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "INDEX_CHANGE", u.text("clikIndexChange"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let bubbles = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let cancelable = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(true))));
        let index = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(-1.0))),
        ));
        let last_index = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(-1.0))),
        ));
        let data = args.get(5).copied().unwrap_or(Null);
        u.set(this, "index", Number(-1.0))?;
        u.set(this, "lastIndex", Number(-1.0))?;
        u.base_init(this, "Event", &[type_, bubbles, cancelable])?;
        u.set(this, "index", index)?;
        u.set(this, "lastIndex", last_index)?;
        u.set(this, "data", data)?;
        Ok(Undefined)
    }
}

pub mod input_event {
    use super::*;
    pub const INPUT_EVENT: Panel = Panel {
        name: "scaleform.clik.events.InputEvent",
        base: "Event",
        interfaces: &[],
        shared: &[Field("INPUT", Kind::String)],
        instance: &[
            Field("details", Kind::Reference),
            Read("handled", get_handled),
            Write("handled", set_handled),
            Method("clone", clone),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_handled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.send(this, "isDefaultPrevented", &[])?)))
    }

    fn set_handled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(value) {
            u.send(this, "preventDefault", &[])?;
        }
        Ok(Undefined)
    }

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("scaleform.clik.events.InputEvent")?,
            &[u.get(this, "type")?, u.get(this, "details")?],
        )
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                this,
                "formatToString",
                &[u.text("InputEvent"), u.text("type"), u.text("details")],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "INPUT", u.text("input"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let details = Value::arg(args, 1);
        u.base_init(this, "Event", &[type_, Flag(true), Flag(true)])?;
        u.set(this, "details", details)?;
        Ok(Undefined)
    }
}

pub mod list_event {
    use super::*;
    pub const LIST_EVENT: Panel = Panel {
        name: "scaleform.clik.events.ListEvent",
        base: "Event",
        interfaces: &[],
        shared: &[
            Field("ITEM_CLICK", Kind::String),
            Field("ITEM_PRESS", Kind::String),
            Field("ITEM_ROLL_OVER", Kind::String),
            Field("ITEM_ROLL_OUT", Kind::String),
            Field("ITEM_DOUBLE_CLICK", Kind::String),
            Field("INDEX_CHANGE", Kind::String),
        ],
        instance: &[
            Field("itemRenderer", Kind::Reference),
            Field("itemData", Kind::Reference),
            Field("index", Kind::Int),
            Field("columnIndex", Kind::Int),
            Field("rowIndex", Kind::Int),
            Field("controllerIdx", Kind::Uint),
            Field("buttonIdx", Kind::Uint),
            Field("isKeyboard", Kind::Boolean),
            Method("clone", clone),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("scaleform.clik.events.ListEvent")?,
            &[
                u.get(this, "type")?,
                u.get(this, "bubbles")?,
                u.get(this, "cancelable")?,
                u.get(this, "index")?,
                u.get(this, "columnIndex")?,
                u.get(this, "rowIndex")?,
                u.get(this, "itemRenderer")?,
                u.get(this, "itemData")?,
                u.get(this, "controllerIdx")?,
                u.get(this, "buttonIdx")?,
                u.get(this, "isKeyboard")?,
            ],
        )
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                this,
                "formatToString",
                &[
                    u.text("ListEvent"),
                    u.text("type"),
                    u.text("bubbles"),
                    u.text("cancelable"),
                    u.text("index"),
                    u.text("columnIndex"),
                    u.text("rowIndex"),
                    u.text("itemRenderer"),
                    u.text("itemData"),
                    u.text("controllerIdx"),
                    u.text("buttonIdx"),
                    u.text("isKeyboard"),
                ],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ITEM_CLICK", u.text("itemClick"))?;
        u.set(this, "ITEM_PRESS", u.text("itemPress"))?;
        u.set(this, "ITEM_ROLL_OVER", u.text("itemRollOver"))?;
        u.set(this, "ITEM_ROLL_OUT", u.text("itemRollOut"))?;
        u.set(this, "ITEM_DOUBLE_CLICK", u.text("itemDoubleClick"))?;
        u.set(this, "INDEX_CHANGE", u.text("listIndexChange"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let bubbles = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let cancelable = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(true))));
        let index = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(-1.0))),
        ));
        let column_index = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(-1.0))),
        ));
        let row_index = Number(f64::from(
            u.int(args.get(5).copied().unwrap_or(Number(-1.0))),
        ));
        let item_renderer = args.get(6).copied().unwrap_or(Null);
        let item_data = args.get(7).copied().unwrap_or(Null);
        let controller_idx = Number(f64::from(
            u.int(args.get(8).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let button_idx = Number(f64::from(
            u.int(args.get(9).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let is_keyboard = Flag(u.truth(args.get(10).copied().unwrap_or(Flag(false))));
        u.set(this, "index", Number(-1.0))?;
        u.set(this, "columnIndex", Number(-1.0))?;
        u.set(this, "rowIndex", Number(-1.0))?;
        u.base_init(this, "Event", &[type_, bubbles, cancelable])?;
        u.set(this, "itemRenderer", item_renderer)?;
        u.set(this, "itemData", item_data)?;
        u.set(this, "index", index)?;
        u.set(this, "rowIndex", row_index)?;
        u.set(this, "columnIndex", column_index)?;
        u.set(this, "controllerIdx", controller_idx)?;
        u.set(this, "buttonIdx", button_idx)?;
        u.set(this, "isKeyboard", is_keyboard)?;
        Ok(Undefined)
    }
}

pub mod resize_event {
    use super::*;
    pub const RESIZE_EVENT: Panel = Panel {
        name: "scaleform.clik.events.ResizeEvent",
        base: "Event",
        interfaces: &[],
        shared: &[
            Field("RESIZE", Kind::String),
            Field("SCOPE_ORIGINALS_UPDATE", Kind::String),
        ],
        instance: &[
            Field("scaleX", Kind::Number),
            Field("scaleY", Kind::Number),
            Method("toString", to_string),
            Method("clone", clone),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                this,
                "formatToString",
                &[
                    u.text("ResizeEvent"),
                    u.text("type"),
                    u.text("scaleX"),
                    u.text("scaleY"),
                ],
            )?,
            Kind::String,
        ))
    }

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("scaleform.clik.events.ResizeEvent")?,
            &[
                u.get(this, "type")?,
                u.get(this, "scaleX")?,
                u.get(this, "scaleY")?,
            ],
        )
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RESIZE", u.text("resize"))?;
        u.set(
            this,
            "SCOPE_ORIGINALS_UPDATE",
            u.text("scopeOriginalsUpdate"),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let scale_x = Number(u.number(Value::arg(args, 1)));
        let scale_y = Number(u.number(Value::arg(args, 2)));
        u.set(this, "scaleX", Number(1.0))?;
        u.set(this, "scaleY", Number(1.0))?;
        u.base_init(this, "Event", &[type_, Flag(false), Flag(false)])?;
        u.set(this, "scaleX", scale_x)?;
        u.set(this, "scaleY", scale_y)?;
        Ok(Undefined)
    }
}

pub mod slider_event {
    use super::*;
    pub const SLIDER_EVENT: Panel = Panel {
        name: "scaleform.clik.events.SliderEvent",
        base: "Event",
        interfaces: &[],
        shared: &[Field("VALUE_CHANGE", Kind::String)],
        instance: &[
            Field("value", Kind::Number),
            Method("clone", clone),
            Method("toString", to_string),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn clone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("scaleform.clik.events.SliderEvent")?,
            &[
                u.get(this, "type")?,
                u.get(this, "bubbles")?,
                u.get(this, "cancelable")?,
                u.get(this, "value")?,
            ],
        )
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.send(
                this,
                "formatToString",
                &[
                    u.text("SliderEvent"),
                    u.text("type"),
                    u.text("bubbles"),
                    u.text("cancelable"),
                    u.text("value"),
                ],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "VALUE_CHANGE", u.text("valueChange"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let bubbles = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        let cancelable = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(true))));
        let value = Number(u.number(args.get(3).copied().unwrap_or(Number(-1.0))));
        u.set(this, "value", Number(-1.0))?;
        u.base_init(this, "Event", &[type_, bubbles, cancelable])?;
        u.set(this, "value", value)?;
        Ok(Undefined)
    }
}
