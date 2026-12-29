use super::*;

pub mod marker_type {
    use super::*;
    pub const MARKER_TYPE: Panel = Panel {
        name: "survarium.constants.MarkerType",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("GRENADE", Kind::Uint),
            Field("TRAP", Kind::Uint),
            Field("SMOKE", Kind::Uint),
            Field("TOXIC_SMOKE", Kind::Uint),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TRAP", Number(1.0))?;
        u.set(this, "SMOKE", Number(3.0))?;
        u.set(this, "TOXIC_SMOKE", Number(4.0))?;
        Ok(Undefined)
    }
}
