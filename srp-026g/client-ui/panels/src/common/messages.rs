use super::*;

pub mod message_accept {
    use super::*;
    pub const MESSAGE_ACCEPT: Panel = Panel {
        name: "survarium.messages.MessageAccept",
        base: "survarium.messages.MessageAcceptBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnAccept", Kind::Reference),
            Field("btnCancel", Kind::Reference),
            Field("btnClose", Kind::Reference),
            Method("configUI", config_ui),
        ],
        start: None,
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "btnAccept")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("ok")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.set(
            u.get(this, "btnCancel")?,
            "label",
            u.send(
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("cancel")],
                )?,
                "toUpperCase",
                &[],
            )?,
        )?;
        u.base_send(
            this,
            "survarium.messages.MessageAcceptBase",
            "configUI",
            &[],
        )?;
        u.send(
            u.get(this, "btnAccept")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageAccept")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "btnCancel")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onMessageCancel")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        if u.truth(u.get(this, "btnClose")?) {
            u.send(
                u.get(this, "btnClose")?,
                "addEventListener",
                &[
                    u.text("buttonClick"),
                    u.get(this, "onMessageCancel")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        u.set(this, "tabEnabled", Flag(true))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let renderer_accept: Value;
        let renderer_cancel: Value;
        u.base_init(this, "survarium.messages.MessageAcceptBase", &[])?;
        if !(u.truth(u.get(this, "btnAccept")?)) {
            renderer_accept = u.cast(
                u.builtin(Builtin::Definition, &[u.text("SrvButtonSkinned")])?,
                u.class("Class")?,
            );
            u.set(this, "btnAccept", u.construct(renderer_accept, &[])?)?;
        }
        if !(u.truth(u.get(this, "btnCancel")?)) {
            renderer_cancel = u.cast(
                u.builtin(Builtin::Definition, &[u.text("SrvButtonSkinned")])?,
                u.class("Class")?,
            );
            u.set(this, "btnCancel", u.construct(renderer_cancel, &[])?)?;
        }
        Ok(Undefined)
    }
}

pub mod message_accept_base {
    use super::*;
    pub const MESSAGE_ACCEPT_BASE: Panel = Panel {
        name: "survarium.messages.MessageAcceptBase",
        base: "survarium.messages.MessageInfoBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("handleInput", handle_input),
            Method("onMessageCancel", on_message_cancel),
        ],
        start: None,
        create: None,
    };

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if (u.truth(u.send(event, "isDefaultPrevented", &[])?))
            || (u.truth(u.get(event, "handled")?))
        {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                0
            } else if case_value == u.get(u.class("Keyboard")?, "ESCAPE")? {
                1
            } else if case_value == u.get(u.class("Keyboard")?, "BACKSPACE")? {
                2
            } else {
                3
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyUp")) {
                    u.send(this, "onMessageAccept", &[Null])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.equals(u.get(details, "value")?, u.text("keyUp"))
                    && u.is(u.path(this, &["stage", "focus"])?, u.class("TextField")?)
                {
                    u.set(u.get(this, "stage")?, "focus", this)?;
                }
                break 'choice1;
            }
            if choice <= 2 {
                if u.equals(u.get(details, "value")?, u.text("keyUp"))
                    && u.is(
                        Flag(!(u.truth(u.path(this, &["stage", "focus"])?))),
                        u.class("TextField")?,
                    )
                {
                    u.send(this, "onMessageCancel", &[Null])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn on_message_cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?],
        )?;
        Ok(Undefined)
    }
}

pub mod message_base {
    use super::*;
    pub const MESSAGE_BASE: Panel = Panel {
        name: "survarium.messages.MessageBase",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("closable", Kind::Boolean),
            Field("_id", Kind::Int),
            Field("_data", Kind::Reference),
            Method("getMessageId", get_message_id),
            Method("setMessageData", set_message_data),
            Read("scale", get_scale),
            Write("scale", set_scale),
            Method("cleanUp", clean_up),
            Method("toString", to_string),
        ],
        start: None,
        create: Some(build),
    };

    fn get_message_id(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_id")?))))
    }

    fn set_message_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0))));
        let message_data = Value::arg(args, 1);
        u.set(this, "_id", id)?;
        u.set(this, "_data", message_data)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_scale(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "actualScaleX")?)))
    }

    fn set_scale(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(this, "setActualScale", &[value, value])?;
        Ok(Undefined)
    }

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "cleanUp")?,
            ],
        )?;
        u.set(this, "_data", Null)?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("MessageWidnow_"),
                u.get(this, "_id")?,
                u.text(" "),
                u.get(this, "name")?,
            ]),
            Kind::String,
        ))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "closable", Flag(true))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "cleanUp")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod message_info_base {
    use super::*;
    pub const MESSAGE_INFO_BASE: Panel = Panel {
        name: "survarium.messages.MessageInfoBase",
        base: "survarium.messages.MessageBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("cleanUp", clean_up),
            Method("handleInput", handle_input),
            Method("configUI", config_ui),
            Method("onMessageAccept", on_message_accept),
        ],
        start: None,
        create: Some(build),
    };

    fn clean_up(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageBase", "cleanUp", &[])?;
        u.send(
            this,
            "removeEventListener",
            &[u.text("input"), u.get(this, "handleInput")?],
        )?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                0
            } else if case_value == u.get(u.class("Keyboard")?, "ESCAPE")? {
                1
            } else {
                2
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyUp")) {
                    u.send(this, "onMessageAccept", &[])?;
                    u.set(event, "handled", Flag(true))?;
                }
                break 'choice1;
            }
            if choice <= 1 {
                if u.equals(u.get(details, "value")?, u.text("keyUp"))
                    && u.is(u.path(this, &["stage", "focus"])?, u.class("TextField")?)
                {
                    u.set(u.get(this, "stage")?, "focus", this)?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.messages.MessageBase", "configUI", &[])?;
        Ok(Undefined)
    }

    fn on_message_accept(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.controls.Message")?,
            "onClick",
            &[u.get(this, "_id")?],
        )?;
        if (u.truth(u.get(this, "_data")?))
            && (u.is(
                u.path(this, &["_data", "acceptCallback"])?,
                u.class("Function")?,
            ))
        {
            u.send(u.get(this, "_data")?, "acceptCallback", &[])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.messages.MessageBase", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(13.0)],
        )?;
        Ok(Undefined)
    }
}
