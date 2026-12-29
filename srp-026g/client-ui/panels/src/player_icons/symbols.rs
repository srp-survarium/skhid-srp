use super::*;

pub const ICON_BOX: Panel = Panel {
    name: "icon_box",
    base: "MovieClip",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};

pub mod marker_label {
    use super::*;
    pub const MARKER_LABEL: Panel = Panel {
        name: "MarkerLabel",
        base: "survarium.controls.SrvLabel",
        interfaces: &[],
        shared: &[],
        instance: &[
            Method("frame1", frame1),
            Method("frame4", frame4),
            Method("frame8", frame8),
            Method("frame12", frame12),
            Method("frame22", frame22),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn frame4(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame8(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame12(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame22(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "survarium.controls.SrvLabel", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(3.0),
                u.get(this, "frame4")?,
                Number(7.0),
                u.get(this, "frame8")?,
                Number(11.0),
                u.get(this, "frame12")?,
                Number(21.0),
                u.get(this, "frame22")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod marker_renderer {
    use super::*;
    pub const MARKER_RENDERER: Panel = Panel {
        name: "MarkerRenderer",
        base: "survarium.controls.HUDMarker",
        interfaces: &[],
        shared: &[],
        instance: &[Field("_smoke", Kind::Reference), Write("type", set_type)],
        start: None,
        create: None,
    };

    fn set_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        if u.truth(u.get(this, "_smoke")?) {
            u.send(this, "removeChild", &[u.get(this, "_smoke")?])?;
            u.set(this, "_smoke", Null)?;
        }
        let smoke = Flag(u.truth({
            let test = Flag(u.equals(value, Number(3.0)));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(value, Number(4.0)))
            }
        }));
        u.set(u.get(this, "icon")?, "visible", Flag(!(u.truth(smoke))))?;
        if u.truth(smoke) {
            u.set(
                this,
                "_smoke",
                u.construct(
                    u.class("survarium.controls.SmokeMark")?,
                    &[Flag(u.equals(value, Number(4.0)))],
                )?,
            )?;
            u.set(
                u.path(this, &["_smoke", "transform"])?,
                "matrix",
                u.path(this, &["icon", "transform", "matrix"])?,
            )?;
            u.send(
                this,
                "addChildAt",
                &[
                    u.get(this, "_smoke")?,
                    u.plus(
                        u.send(this, "getChildIndex", &[u.get(this, "icon")?])?,
                        Number(1.0),
                    ),
                ],
            )?;
        } else {
            u.base_set(this, "survarium.controls.HUDMarker", "type", value)?;
        }
        Ok(Undefined)
    }
}

pub const PLAYER_NAME_RENDERER: Panel = Panel {
    name: "PlayerNameRenderer",
    base: "survarium.controls.HUDMarker",
    interfaces: &[],
    shared: &[],
    instance: &[],
    start: None,
    create: None,
};
