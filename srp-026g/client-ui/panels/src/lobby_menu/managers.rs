use super::*;

pub mod subsystem_manager {
    use super::*;
    pub const SUBSYSTEM_MANAGER: Panel = Panel {
        name: "survarium.managers.SubsystemManager",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_subsystems", Kind::Reference),
            Method("addSubsystem", add_subsystem),
            Method("setSybsystemEnabled", set_sybsystem_enabled),
            Method("setSybsystemActive", set_sybsystem_active),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn add_subsystem(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let renderer = Value::arg(args, 1);
        u.put(u.get(this, "_subsystems")?, value, renderer)?;
        Ok(Undefined)
    }

    fn set_sybsystem_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let subsystem = u.coerce(Value::arg(args, 0), Kind::String);
        let value = Flag(u.truth(Value::arg(args, 1)));
        u.set(
            u.cast(
                u.at(u.get(this, "_subsystems")?, subsystem)?,
                u.class("survarium.interfaces.ISubSystem")?,
            ),
            "subsystem_enable",
            value,
        )?;
        Ok(Undefined)
    }

    fn set_sybsystem_active(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let subsystem = u.coerce(Value::arg(args, 0), Kind::String);
        let value = Flag(u.truth(Value::arg(args, 1)));
        u.set(
            u.cast(
                u.at(u.get(this, "_subsystems")?, subsystem)?,
                u.class("survarium.interfaces.ISubSystem")?,
            ),
            "subsystem_active",
            value,
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_subsystems",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        Ok(Undefined)
    }
}
