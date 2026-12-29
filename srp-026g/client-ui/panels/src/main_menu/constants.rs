use super::*;

pub mod key_bind_group {
    use super::*;
    pub const KEY_BIND_GROUP: Panel = Panel {
        name: "survarium.constants.KeyBindGroup",
        base: "Object",
        interfaces: &[],
        shared: &[Field("LOBBY", Kind::Int), Field("CHAT", Kind::Int)],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CHAT", Number(1.0))?;
        Ok(Undefined)
    }
}
