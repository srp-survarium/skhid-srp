use super::*;

pub mod data_provider {
    use super::*;
    pub const DATA_PROVIDER: Panel = Panel {
        name: "scaleform.clik.data.DataProvider",
        base: "Array",
        interfaces: &[
            "scaleform.clik.interfaces.IDataProvider",
            "IEventDispatcher",
        ],
        shared: &[],
        instance: &[
            Field("dispatcher", Kind::Reference),
            Method("indexOf", index_of),
            Method("requestItemAt", request_item_at),
            Method("requestItemRange", request_item_range),
            Method("cleanUp", clean_up),
            Method("invalidate", invalidate),
            Method("setSource", set_source),
            Method("toString", to_string),
            Method("parseSource", parse_source),
            Method("addEventListener", add_event_listener),
            Method("removeEventListener", remove_event_listener),
            Method("dispatchEvent", dispatch_event),
            Method("hasEventListener", has_event_listener),
            Method("willTrigger", will_trigger),
        ],
        start: None,
        create: Some(build),
    };

    fn index_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let call_back = args.get(1).copied().unwrap_or(Null);

        let index = Number(f64::from(u.int(u.base_send(
            this,
            "Array",
            "indexOf",
            &[item],
        )?)));
        if !call_back.missing() {
            u.call(call_back, &[index])?;
        }
        Ok(Number(f64::from(u.int(index))))
    }

    fn request_item_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let call_back = args.get(1).copied().unwrap_or(Null);

        let item = u.at(this, index)?;
        if !call_back.missing() {
            u.call(call_back, &[item])?;
        }
        Ok(item)
    }

    fn request_item_range(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let start_position = Number(f64::from(u.int(Value::arg(args, 0))));
        let end_position = Number(f64::from(u.int(Value::arg(args, 1))));
        let call_back = args.get(2).copied().unwrap_or(Null);

        let items = u.send(
            this,
            "slice",
            &[start_position, u.plus(end_position, Number(1.0))],
        )?;
        if !call_back.missing() {
            u.call(call_back, &[items])?;
        }
        Ok(items)
    }

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "splice", &[Number(0.0), u.get(this, "length")?])?;
        Ok(Undefined)
    }

    fn invalidate(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "dispatcher")?,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn set_source(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = Value::arg(args, 0);
        u.send(this, "parseSource", &[source])?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK DataProvider "),
                u.send(this, "join", &[u.text(",")])?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn parse_source(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = Value::arg(args, 0);

        if source.missing() {
            return Ok(Undefined);
        }
        let count = Number(f64::from(u.int(u.get(source, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            u.put(this, i, u.at(source, i)?)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn add_event_listener(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let listener = Value::arg(args, 1);
        let use_capture = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let priority = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(0.0))),
        ));
        let use_weak_reference = Flag(u.truth(args.get(4).copied().unwrap_or(Flag(false))));
        u.send(
            u.get(this, "dispatcher")?,
            "addEventListener",
            &[type_, listener, use_capture, priority, use_weak_reference],
        )?;
        Ok(Undefined)
    }

    fn remove_event_listener(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let listener = Value::arg(args, 1);
        let use_capture = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        u.send(
            u.get(this, "dispatcher")?,
            "removeEventListener",
            &[type_, listener, use_capture],
        )?;
        Ok(Undefined)
    }

    fn dispatch_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        Ok(Flag(u.truth(u.send(
            u.get(this, "dispatcher")?,
            "dispatchEvent",
            &[event],
        )?)))
    }

    fn has_event_listener(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.truth(u.send(
            u.get(this, "dispatcher")?,
            "hasEventListener",
            &[type_],
        )?)))
    }

    fn will_trigger(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.truth(u.send(
            u.get(this, "dispatcher")?,
            "willTrigger",
            &[type_],
        )?)))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = args.first().copied().unwrap_or(Null);
        u.base_init(this, "Array", &[])?;
        u.set(
            this,
            "dispatcher",
            u.construct(u.class("EventDispatcher")?, &[this])?,
        )?;
        u.send(this, "parseSource", &[source])?;
        Ok(Undefined)
    }
}

pub mod data_provider_hud {
    use super::*;
    pub const DATA_PROVIDER_HUD: Panel = Panel {
        name: "scaleform.clik.data.DataProvider",
        base: "Array",
        interfaces: &[
            "scaleform.clik.interfaces.IDataProvider",
            "IEventDispatcher",
        ],
        shared: &[],
        instance: &[
            Field("dispatcher", Kind::Reference),
            Method("indexOf", index_of),
            Method("requestItemAt", request_item_at),
            Method("requestItemRange", request_item_range),
            Method("cleanUp", clean_up),
            Method("invalidate", invalidate),
            Method("setSource", set_source),
            Method("toString", to_string),
            Method("parseSource", parse_source),
            Method("addEventListener", add_event_listener),
            Method("removeEventListener", remove_event_listener),
            Method("dispatchEvent", dispatch_event),
            Method("hasEventListener", has_event_listener),
            Method("willTrigger", will_trigger),
        ],
        start: None,
        create: Some(build),
    };

    fn index_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        let call_back = args.get(1).copied().unwrap_or(Null);

        let index = Number(f64::from(u.int(u.base_send(
            this,
            "Array",
            "indexOf",
            &[item],
        )?)));
        if !call_back.missing() {
            u.call(call_back, &[index])?;
        }
        Ok(Number(f64::from(u.int(index))))
    }

    fn request_item_at(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let call_back = args.get(1).copied().unwrap_or(Null);

        let item = u.at(this, index)?;
        if !call_back.missing() {
            u.call(call_back, &[item])?;
        }
        Ok(item)
    }

    fn request_item_range(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let start_position = Number(f64::from(u.int(Value::arg(args, 0))));
        let end_position = Number(f64::from(u.int(Value::arg(args, 1))));
        let call_back = args.get(2).copied().unwrap_or(Null);

        let items = u.send(
            this,
            "slice",
            &[start_position, u.plus(end_position, Number(1.0))],
        )?;
        if !call_back.missing() {
            u.call(call_back, &[items])?;
        }
        Ok(items)
    }

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "splice", &[Number(0.0), u.get(this, "length")?])?;
        Ok(Undefined)
    }

    fn invalidate(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "dispatcher")?,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CHANGE")?])?],
        )?;
        Ok(Undefined)
    }

    fn set_source(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = Value::arg(args, 0);
        u.send(this, "parseSource", &[source])?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK DataProvider "),
                u.send(this, "join", &[u.text(",")])?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn parse_source(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = Value::arg(args, 0);

        if source.missing() {
            return Ok(Undefined);
        }
        let l = Number(f64::from(u.int(u.get(source, "length")?) as u32));
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            u.put(this, i, u.at(source, i)?)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn add_event_listener(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let listener = Value::arg(args, 1);
        let use_capture = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let priority = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(0.0))),
        ));
        let use_weak_reference = Flag(u.truth(args.get(4).copied().unwrap_or(Flag(false))));
        u.send(
            u.get(this, "dispatcher")?,
            "addEventListener",
            &[type_, listener, use_capture, priority, use_weak_reference],
        )?;
        Ok(Undefined)
    }

    fn remove_event_listener(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let listener = Value::arg(args, 1);
        let use_capture = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        u.send(
            u.get(this, "dispatcher")?,
            "removeEventListener",
            &[type_, listener, use_capture],
        )?;
        Ok(Undefined)
    }

    fn dispatch_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        Ok(Flag(u.truth(u.send(
            u.get(this, "dispatcher")?,
            "dispatchEvent",
            &[event],
        )?)))
    }

    fn has_event_listener(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.truth(u.send(
            u.get(this, "dispatcher")?,
            "hasEventListener",
            &[type_],
        )?)))
    }

    fn will_trigger(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(u.truth(u.send(
            u.get(this, "dispatcher")?,
            "willTrigger",
            &[type_],
        )?)))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let source = args.first().copied().unwrap_or(Null);
        u.base_init(this, "Array", &[])?;
        u.set(
            this,
            "dispatcher",
            u.construct(u.class("EventDispatcher")?, &[this])?,
        )?;
        u.send(this, "parseSource", &[source])?;
        Ok(Undefined)
    }
}

pub mod list_data {
    use super::*;
    pub const LIST_DATA: Panel = Panel {
        name: "scaleform.clik.data.ListData",
        base: "Object",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("index", Kind::Uint),
            Field("label", Kind::String),
            Field("selected", Kind::Boolean),
            Method("toString", to_string),
        ],
        start: None,
        create: Some(build),
    };

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[ListData "),
                u.get(this, "index")?,
                u.text(", "),
                u.get(this, "label")?,
                u.text(", "),
                u.get(this, "selected")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let label = u.coerce(
            args.get(1).copied().unwrap_or(u.text("Empty")),
            Kind::String,
        );
        let selected = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        u.set(this, "label", u.text("Empty"))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "index", index)?;
        u.set(this, "label", label)?;
        u.set(this, "selected", selected)?;
        Ok(Undefined)
    }
}
