//! Public names used by artwork inspection and controls shared between
//! views. Screen handlers use the typed caption API directly.
use super::*;

pub const LOCALIZATION: Panel = Panel {
    name: "survarium.data.LocalizationData",
    base: "Object",
    interfaces: &[],
    shared: &[
        Method("setData", install),
        Method("getName", get),
        Method("format", format),
    ],
    instance: &[],
    start: None,
    create: None,
};

fn install(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    u.install_translations(Value::arg(args, 0))
}

fn get(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    Ok(u.translated(Value::arg(args, 0)))
}

fn format(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    u.formatted(args)
}
