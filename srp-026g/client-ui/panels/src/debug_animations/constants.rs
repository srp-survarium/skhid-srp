use super::*;

pub mod text_align {
    use super::*;
    pub const TEXT_ALIGN: Panel = Panel {
        name: "survarium.constants.TextAlign",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("LEFT", Kind::Int),
            Field("CENTER", Kind::Int),
            Field("RIGHT", Kind::Int),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CENTER", Number(1.0))?;
        u.set(this, "RIGHT", Number(2.0))?;
        Ok(Undefined)
    }
}
