use super::*;

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "shared_components_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnNoscale", Kind::Reference),
            Field("btnFilter", Kind::Reference),
            Field("scrollBar", Kind::Reference),
            Field("btnClose", Kind::Reference),
            Field("btnNormal", Kind::Reference),
            Field("text_inpput", Kind::Reference),
            Field("progressIndicator", Kind::Reference),
            Field("btnIgnore", Kind::Reference),
            Field("list", Kind::Reference),
            Field("btnHide", Kind::Reference),
            Field("playersList", Kind::Reference),
            Field("questIcon", Kind::Reference),
            Field("btnNormalRed", Kind::Reference),
            Field("profileTab", Kind::Reference),
            Field("checkbox_radio_short", Kind::Reference),
            Field("checkbox_normal", Kind::Reference),
            Field("checkBoxRegularCost", Kind::Reference),
            Field("srvProfileTab", Kind::Reference),
            Field("objectIcon", Kind::Reference),
            Field("checkbox_radio", Kind::Reference),
            Method(
                "__setProp_checkbox_normal_Scene1_",
                __set_prop_checkbox_normal_scene1_,
            ),
            Method(
                "__setProp_checkbox_radio_Scene1_",
                __set_prop_checkbox_radio_scene1_,
            ),
            Method("__setProp_list_Scene1_", __set_prop_list_scene1_),
            Method(
                "__setProp_playersList_Scene1_",
                __set_prop_players_list_scene1_,
            ),
            Method(
                "__setProp_text_inpput_Scene1_",
                __set_prop_text_inpput_scene1_,
            ),
            Method(
                "__setProp_checkbox_radio_short_Scene1_",
                __set_prop_checkbox_radio_short_scene1_,
            ),
            Method(
                "__setProp_btnNormal_Scene1_buttons_0",
                __set_prop_btn_normal_scene1_buttons_0,
            ),
            Method(
                "__setProp_btnNormalRed_Scene1_buttons_0",
                __set_prop_btn_normal_red_scene1_buttons_0,
            ),
            Method(
                "__setProp_btnNoscale_Scene1_buttons_0",
                __set_prop_btn_noscale_scene1_buttons_0,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_checkbox_normal_scene1_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_normal")?,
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

        u.set(u.get(this, "checkbox_normal")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "checkbox_normal")?, "data", u.text(""))?;
        u.set(u.get(this, "checkbox_normal")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkbox_normal")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "checkbox_normal")?, "focusable", Flag(true))?;
        u.set(u.get(this, "checkbox_normal")?, "label", u.text(""))?;
        u.set(u.get(this, "checkbox_normal")?, "selected", Flag(false))?;
        u.set(u.get(this, "checkbox_normal")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_normal")?,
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

    fn __set_prop_checkbox_radio_scene1_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_radio")?,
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

        u.set(u.get(this, "checkbox_radio")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "checkbox_radio")?, "data", u.text(""))?;
        u.set(u.get(this, "checkbox_radio")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkbox_radio")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "checkbox_radio")?, "focusable", Flag(true))?;
        u.set(u.get(this, "checkbox_radio")?, "label", u.text(""))?;
        u.set(u.get(this, "checkbox_radio")?, "selected", Flag(false))?;
        u.set(u.get(this, "checkbox_radio")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_radio")?,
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

    fn __set_prop_list_scene1_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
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
        u.set(u.get(this, "list")?, "rowHeight", Number(100.0))?;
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

    fn __set_prop_players_list_scene1_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "playersList")?,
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

        u.set(u.get(this, "playersList")?, "draggable", Flag(false))?;
        u.set(u.get(this, "playersList")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "playersList")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "playersList")?, "focusable", Flag(true))?;
        u.set(u.get(this, "playersList")?, "itemRendererName", u.text(""))?;
        u.set(
            u.get(this, "playersList")?,
            "itemRendererInstanceName",
            u.text(""),
        )?;
        u.set(u.get(this, "playersList")?, "margin", Number(2.0))?;
        u.set(
            u.get(this, "playersList")?,
            "inspectablePadding",
            u.record(&[
                ("top", Number(4.0)),
                ("right", Number(4.0)),
                ("bottom", Number(4.0)),
                ("left", Number(4.0)),
            ]),
        )?;
        u.set(u.get(this, "playersList")?, "rowHeight", Number(35.0))?;
        u.set(u.get(this, "playersList")?, "scrollBar", u.text(""))?;
        u.set(u.get(this, "playersList")?, "scrollYPadding", Number(0.0))?;
        u.set(u.get(this, "playersList")?, "visible", Flag(true))?;
        u.set(u.get(this, "playersList")?, "wrapping", u.text("normal"))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "playersList")?,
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

    fn __set_prop_text_inpput_scene1_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "text_inpput")?,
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

        u.set(u.get(this, "text_inpput")?, "actAsButton", Flag(true))?;
        u.set(u.get(this, "text_inpput")?, "defaultText", u.text(""))?;
        u.set(
            u.get(this, "text_inpput")?,
            "displayAsPassword",
            Flag(false),
        )?;
        u.set(u.get(this, "text_inpput")?, "editable", Flag(true))?;
        u.set(u.get(this, "text_inpput")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "text_inpput")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "text_inpput")?, "focusable", Flag(true))?;
        u.set(u.get(this, "text_inpput")?, "maxChars", Number(120.0))?;
        u.set(u.get(this, "text_inpput")?, "text", u.text(""))?;
        u.set(u.get(this, "text_inpput")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "text_inpput")?,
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

    fn __set_prop_checkbox_radio_short_scene1_(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_radio_short")?,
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

        u.set(
            u.get(this, "checkbox_radio_short")?,
            "autoSize",
            u.text("none"),
        )?;
        u.set(u.get(this, "checkbox_radio_short")?, "data", u.text(""))?;
        u.set(u.get(this, "checkbox_radio_short")?, "enabled", Flag(false))?;
        u.set(
            u.get(this, "checkbox_radio_short")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "checkbox_radio_short")?,
            "focusable",
            Flag(true),
        )?;
        u.set(u.get(this, "checkbox_radio_short")?, "label", u.text(""))?;
        u.set(
            u.get(this, "checkbox_radio_short")?,
            "selected",
            Flag(false),
        )?;
        u.set(u.get(this, "checkbox_radio_short")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_radio_short")?,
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

    fn __set_prop_btn_normal_scene1_buttons_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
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

    fn __set_prop_btn_normal_red_scene1_buttons_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnNormalRed")?,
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

        u.set(u.get(this, "btnNormalRed")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btnNormalRed")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "btnNormalRed")?, "data", u.text(""))?;
        u.set(u.get(this, "btnNormalRed")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "btnNormalRed")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "btnNormalRed")?, "focusable", Flag(true))?;
        u.set(u.get(this, "btnNormalRed")?, "label", u.text("red_label"))?;
        u.set(u.get(this, "btnNormalRed")?, "selected", Flag(false))?;
        u.set(
            u.get(this, "btnNormalRed")?,
            "tooltipRendererName",
            u.text(""),
        )?;
        u.set(u.get(this, "btnNormalRed")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btnNormalRed")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnNormalRed")?,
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

    fn __set_prop_btn_noscale_scene1_buttons_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnNoscale")?,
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

        u.set(u.get(this, "btnNoscale")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btnNoscale")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "btnNoscale")?, "data", u.text(""))?;
        u.set(u.get(this, "btnNoscale")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "btnNoscale")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "btnNoscale")?, "focusable", Flag(true))?;
        u.set(u.get(this, "btnNoscale")?, "label", u.text("label"))?;
        u.set(u.get(this, "btnNoscale")?, "selected", Flag(false))?;
        u.set(
            u.get(this, "btnNoscale")?,
            "tooltipRendererName",
            u.text(""),
        )?;
        u.set(u.get(this, "btnNoscale")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btnNoscale")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btnNoscale")?,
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
        u.send(this, "__setProp_checkbox_normal_Scene1_", &[])?;
        u.send(this, "__setProp_checkbox_radio_Scene1_", &[])?;
        u.send(this, "__setProp_list_Scene1_", &[])?;
        u.send(this, "__setProp_playersList_Scene1_", &[])?;
        u.send(this, "__setProp_text_inpput_Scene1_", &[])?;
        u.send(this, "__setProp_checkbox_radio_short_Scene1_", &[])?;
        u.send(this, "__setProp_btnNormal_Scene1_buttons_0", &[])?;
        u.send(this, "__setProp_btnNormalRed_Scene1_buttons_0", &[])?;
        u.send(this, "__setProp_btnNoscale_Scene1_buttons_0", &[])?;
        Ok(Undefined)
    }
}

pub mod tooltip_column_48 {
    use super::*;
    pub const TOOLTIP_COLUMN_48: Panel = Panel {
        name: "shared_components_fla.tooltipColumn_48",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("textFieldRow1", Kind::Reference),
            Field("textFieldRow2", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("textFieldRow3", Kind::Reference),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("scaleform.gfx.TextFieldEx")?,
            "setVerticalAlign",
            &[u.get(this, "textFieldLabel")?, u.text("center")],
        )?;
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
