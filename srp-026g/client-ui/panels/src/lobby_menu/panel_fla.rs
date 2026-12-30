use super::*;

pub mod bandles_list_28 {
    use super::*;
    pub const BANDLES_LIST_28: Panel = Panel {
        name: "panel_fla.BandlesList_28",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("background", Kind::Reference),
            Field("list", Kind::Reference),
            Field("textField", Kind::Reference),
            Method("__setProp_list_BandlesList_", __set_prop_list_bandles_list_),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_list_bandles_list_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "list")?,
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

        u.set(u.get(this, "list")?, "enabled", Flag(true))?;
        u.set(u.get(this, "list")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "list")?, "focusable", Flag(true))?;
        u.set(u.get(this, "list")?, "itemRendererName", u.text(""))?;
        u.set(u.get(this, "list")?, "itemRendererInstanceName", u.text(""))?;
        u.set(u.get(this, "list")?, "margin", Number(0.0))?;
        u.set(
            u.get(this, "list")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(0.0)),
                ("right", Number(0.0)),
                ("bottom", Number(0.0)),
                ("left", Number(0.0)),
            ]),
        )?;
        u.set(u.get(this, "list")?, "rowHeight", Number(132.0))?;
        u.set(u.get(this, "list")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "list")?, "visible", Flag(true))?;
        u.set(u.get(this, "list")?, "wrapping", u.text("normal"))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "list")?,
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
        u.send(this, "__setProp_list_BandlesList_", &[])?;
        Ok(Undefined)
    }
}

pub mod glow_light_inventory_18 {
    use super::*;
    pub const GLOW_LIGHT_INVENTORY_18: Panel = Panel {
        name: "panel_fla.glowLightInventory_18",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1), Method("frame80", frame80)],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn frame80(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(79.0),
                u.get(this, "frame80")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "panel_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("slotList", Kind::Reference),
            Field("slotWeapon", Kind::Reference),
            Field("checkbox_autobuy", Kind::Reference),
            Method(
                "__setProp_checkbox_autobuy_Scene1_paperdoll_ful_0",
                __set_prop_checkbox_autobuy_scene1_paperdoll_ful_0,
            ),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_checkbox_autobuy_scene1_paperdoll_ful_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_autobuy")?,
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

        u.set(u.get(this, "checkbox_autobuy")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "checkbox_autobuy")?, "data", u.text(""))?;
        u.set(u.get(this, "checkbox_autobuy")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkbox_autobuy")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "checkbox_autobuy")?, "focusable", Flag(true))?;
        u.set(u.get(this, "checkbox_autobuy")?, "label", u.text(""))?;
        u.set(u.get(this, "checkbox_autobuy")?, "selected", Flag(false))?;
        u.set(u.get(this, "checkbox_autobuy")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_autobuy")?,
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

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(0.0), u.get(this, "frame1")?],
        )?;
        u.send(
            this,
            "__setProp_checkbox_autobuy_Scene1_paperdoll_ful_0",
            &[],
        )?;
        Ok(Undefined)
    }
}

pub mod modifiers_container_13 {
    use super::*;
    pub const MODIFIERS_CONTAINER_13: Panel = Panel {
        name: "panel_fla.modifiersContainer_13",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("camoSlot", Kind::Reference),
            Field("background", Kind::Reference),
            Field("decalSlot", Kind::Reference),
            Field("btnCancel", Kind::Reference),
            Field("textField", Kind::Reference),
            Field("decalSlot2", Kind::Reference),
            Field("decalSlot1", Kind::Reference),
            Method(
                "__setProp_btnCancel_modifiersContainer_",
                __set_prop_btn_cancel_modifiers_container_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_btn_cancel_modifiers_container_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnCancel")?,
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

        u.set(u.get(this, "btnCancel")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btnCancel")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "btnCancel")?, "data", u.text(""))?;
        u.set(u.get(this, "btnCancel")?, "enabled", Flag(true))?;
        u.set(u.get(this, "btnCancel")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "btnCancel")?, "focusable", Flag(true))?;
        u.set(u.get(this, "btnCancel")?, "label", u.text("label"))?;
        u.set(u.get(this, "btnCancel")?, "selected", Flag(false))?;
        u.set(u.get(this, "btnCancel")?, "tooltipRendererName", u.text(""))?;
        u.set(u.get(this, "btnCancel")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btnCancel")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnCancel")?,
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
        u.send(this, "__setProp_btnCancel_modifiersContainer_", &[])?;
        Ok(Undefined)
    }
}

pub mod profile_labels_body_13 {
    use super::*;
    pub const PROFILE_LABELS_BODY_13: Panel = Panel {
        name: "panel_fla.profile_labels_body_13",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame1", frame1)],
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

pub mod timer_label_25 {
    use super::*;
    pub const TIMER_LABEL_25: Panel = Panel {
        name: "panel_fla.timerLabel_25",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("icon", Kind::Reference),
            Field("textField", Kind::Reference),
            Method("setTime", set_time),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_time(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let time_text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "textField")?, "text", time_text)?;
        u.set(
            u.get(this, "icon")?,
            "x",
            Number(
                ((u.number(u.get(
                    u.send(u.get(this, "textField")?, "getLineMetrics", &[Number(0.0)])?,
                    "x",
                )?)) - (u.number(u.path(this, &["icon", "width"])?)))
                    - (5.0),
            ),
        )?;
        Ok(Undefined)
    }

    fn frame1(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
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

pub mod weight_container_44 {
    use super::*;
    pub const WEIGHT_CONTAINER_44: Panel = Panel {
        name: "panel_fla.WeightContainer_44",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("progress_indicator", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldValue", Kind::Reference),
            Method(
                "__setProp_progress_indicator_WeightContainer_",
                __set_prop_progress_indicator_weight_container_,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_progress_indicator_weight_container_(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "progress_indicator")?,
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

        u.set(u.get(this, "progress_indicator")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "progress_indicator")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "progress_indicator")?, "maximum", Number(100.0))?;
        u.set(u.get(this, "progress_indicator")?, "minimum", Number(0.0))?;
        u.set(u.get(this, "progress_indicator")?, "value", Number(0.0))?;
        u.set(u.get(this, "progress_indicator")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "progress_indicator")?,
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
        u.send(this, "__setProp_progress_indicator_WeightContainer_", &[])?;
        Ok(Undefined)
    }
}
