use super::*;

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "char_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnNormal", Kind::Reference),
            Field("btn", Kind::Reference),
            Method("__setProp_btnNormal_Scene1_", __set_prop_btn_normal_scene1_),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_btn_normal_scene1_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnNormal")?,
                u.text("componentInspectorSetting"),
                Flag(true),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        u.set(u.get(this, "btnNormal")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btnNormal")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "btnNormal")?, "data", u.text(""))?;
        u.set(u.get(this, "btnNormal")?, "enabled", Flag(true))?;
        u.set(u.get(this, "btnNormal")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "btnNormal")?, "focusable", Flag(true))?;
        u.set(u.get(this, "btnNormal")?, "label", u.text("label"))?;
        u.set(u.get(this, "btnNormal")?, "selected", Flag(false))?;
        u.set(u.get(this, "btnNormal")?, "tooltipRendererName", u.text(""))?;
        u.set(u.get(this, "btnNormal")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btnNormal")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnNormal")?,
                u.text("componentInspectorSetting"),
                Flag(false),
            )?;
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(this, "__setProp_btnNormal_Scene1_", &[])?;
        Ok(Undefined)
    }
}

pub mod skill_icon_container_28 {
    use super::*;
    pub const SKILL_ICON_CONTAINER_28: Panel = Panel {
        name: "char_fla.skillIconContainer_28",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("maskSprite", Kind::Reference),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "mask", u.get(this, "maskSprite")?)?;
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
