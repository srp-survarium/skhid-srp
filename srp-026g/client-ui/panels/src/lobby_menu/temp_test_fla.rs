use super::*;

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "temp_test_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("tile", Kind::Reference),
            Field("itemData", Kind::Reference),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "itemData",
            u.construct(u.class("survarium.data.ItemData")?, &[])?,
        )?;
        u.set(u.get(this, "itemData")?, "name", u.text("name"))?;
        u.set(u.get(this, "itemData")?, "descriptor", Number(100.0))?;
        u.set(
            u.get(this, "itemData")?,
            "itemDescription",
            u.text("itemDescription"),
        )?;
        u.set(u.get(this, "tile")?, "data", u.get(this, "itemData")?)?;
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

pub mod weapon_compare_mc_8 {
    use super::*;
    pub const WEAPON_COMPARE_MC_8: Panel = Panel {
        name: "temp_test_fla.weapon_compare_mc_8",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("background", Kind::Reference),
            Field("indicator", Kind::Reference),
            Method(
                "__setProp_indicator_weapon_compare_mc_",
                __set_prop_indicator_weapon_compare_mc_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_indicator_weapon_compare_mc_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "indicator")?,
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

        u.set(u.get(this, "indicator")?, "enabled", Flag(true))?;
        u.set(u.get(this, "indicator")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "indicator")?, "maximum", Number(100.0))?;
        u.set(u.get(this, "indicator")?, "minimum", Number(0.0))?;
        u.set(u.get(this, "indicator")?, "value", Number(80.0))?;
        u.set(u.get(this, "indicator")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "indicator")?,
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
        u.send(this, "__setProp_indicator_weapon_compare_mc_", &[])?;
        Ok(Undefined)
    }
}
