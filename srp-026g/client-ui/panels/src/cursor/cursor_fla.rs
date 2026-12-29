use super::*;

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "cursor_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("mouse_mc", Kind::Reference),
            Method("onMouseMove", on_mouse_move),
            Method("setCursor", set_cursor),
            Method("onStageResize", on_stage_resize),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn on_mouse_move(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "mouse_mc")?, "x", u.get(this, "mouseX")?)?;
        u.set(u.get(this, "mouse_mc")?, "y", u.get(this, "mouseY")?)?;
        Ok(Undefined)
    }

    fn set_cursor(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let frame = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(u.get(this, "mouse_mc")?, "gotoAndStop", &[frame])?;
        Ok(Undefined)
    }

    fn on_stage_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let w = Number(u.number(u.path(this, &["stage", "stageWidth"])?));
        let h = Number(u.number(u.path(this, &["stage", "stageHeight"])?));
        let mut factor = Number(u.number(
            if u.compare(
                Number((u.number(w)) / (u.number(h))),
                Number(1.85),
                Comparison::Less,
            ) {
                Number((u.number(w)) / (1920.0))
            } else {
                Number((u.number(h)) / (1080.0))
            },
        ));
        if !(u.compare(factor, Number(1.0), Comparison::Greater)) {
            factor = Number(1.0);
        }
        u.set(
            u.get(this, "mouse_mc")?,
            "scaleX",
            u.set(u.get(this, "mouse_mc")?, "scaleY", factor)?,
        )?;
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "mouse_mc")?, "x", u.get(this, "mouseX")?)?;
        u.set(u.get(this, "mouse_mc")?, "y", u.get(this, "mouseY")?)?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "onMouseMove")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onStageResize")?,
            ],
        )?;
        u.send(this, "onStageResize", &[])?;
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
