use super::*;

pub mod tutor_text_contaienr_4 {
    use super::*;
    pub const TUTOR_TEXT_CONTAIENR_4: Panel = Panel {
        name: "tutorialSlides_fla.tutorTextContaienr_4",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("line", Kind::Reference),
            Field("line2", Kind::Reference),
            Field("label", Kind::Reference),
            Field("textField", Kind::Reference),
            Method("frame1", frame1),
        ],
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
