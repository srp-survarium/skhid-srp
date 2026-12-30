use super::*;

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "profiles_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("profileTab2", Kind::Reference),
            Field("btnChangeName", Kind::Reference),
            Field("profileTab", Kind::Reference),
            Method("test", test),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn test(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "profileTab")?,
            "data",
            u.record(&[("label", u.text("IX|set_1")), ("state", Number(0.0))]),
        )?;
        u.send(u.get(this, "profileTab")?, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "profileTab")?,
            "data",
            u.record(&[("label", u.text("IX|set_1")), ("state", Number(2.0))]),
        )?;
        u.send(u.get(this, "profileTab")?, "invalidateData", &[])?;
        u.builtin(Builtin::Timeout, &[u.get(this, "test")?, Number(2000.0)])?;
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
