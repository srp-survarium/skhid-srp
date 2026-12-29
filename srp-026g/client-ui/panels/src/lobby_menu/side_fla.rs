use super::*;

pub mod marker_green_35 {
    use super::*;
    pub const MARKER_GREEN_35: Panel = Panel {
        name: "side_fla.MarkerGreen_35",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Field("renderer", Kind::Reference), Method("frame1", frame1)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        Ok(Undefined)
    }
}
