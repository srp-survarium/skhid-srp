use super::*;

pub mod bonus_item_progress_101 {
    use super::*;
    pub const BONUS_ITEM_PROGRESS_101: Panel = Panel {
        name: "lobby_menu_light_6_fla.bonusItemProgress_101",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("container", Kind::Reference),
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

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "lobby_menu_light_6_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("itemIcon", Kind::Reference),
            Field("notificationContainer", Kind::Reference),
            Field("labelInfo", Kind::Reference),
            Field("test", Kind::Reference),
            Field("progressIndicator", Kind::Reference),
            Field("checkbox_all_traders", Kind::Reference),
            Method(
                "__setProp_labelInfo_Scene1_top_panel_clan_0",
                __set_prop_label_info_scene1_top_panel_clan_0,
            ),
            Method(
                "__setProp_checkbox_all_traders_Scene1_notifications_0",
                __set_prop_checkbox_all_traders_scene1_notifications_0,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_label_info_scene1_top_panel_clan_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "labelInfo")?,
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

        u.set(u.get(this, "labelInfo")?, "autoSize", u.text("left"))?;
        u.set(u.get(this, "labelInfo")?, "enabled", Flag(true))?;
        u.set(u.get(this, "labelInfo")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "labelInfo")?, "text", u.text(""))?;
        u.set(u.get(this, "labelInfo")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "labelInfo")?,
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

    fn __set_prop_checkbox_all_traders_scene1_notifications_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_all_traders")?,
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
            u.get(this, "checkbox_all_traders")?,
            "autoSize",
            u.text("none"),
        )?;
        u.set(u.get(this, "checkbox_all_traders")?, "data", u.text(""))?;
        u.set(u.get(this, "checkbox_all_traders")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "checkbox_all_traders")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(
            u.get(this, "checkbox_all_traders")?,
            "focusable",
            Flag(true),
        )?;
        u.set(
            u.get(this, "checkbox_all_traders")?,
            "label",
            u.text("Все группировки"),
        )?;
        u.set(
            u.get(this, "checkbox_all_traders")?,
            "selected",
            Flag(false),
        )?;
        u.set(u.get(this, "checkbox_all_traders")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "checkbox_all_traders")?,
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
        u.send(this, "__setProp_labelInfo_Scene1_top_panel_clan_0", &[])?;
        u.send(
            this,
            "__setProp_checkbox_all_traders_Scene1_notifications_0",
            &[],
        )?;
        Ok(Undefined)
    }
}

pub mod squad_glow_mc_31 {
    use super::*;
    pub const SQUAD_GLOW_MC_31: Panel = Panel {
        name: "lobby_menu_light_6_fla.squad_glow_mc_31",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[Method("frame105", frame105)],
        start: None,
        create: Some(build),
    };

    fn frame105(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "stop", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[Number(104.0), u.get(this, "frame105")?],
        )?;
        Ok(Undefined)
    }
}

pub mod squad_invite_icon_133 {
    use super::*;
    pub const SQUAD_INVITE_ICON_133: Panel = Panel {
        name: "lobby_menu_light_6_fla.squad_invite_icon_133",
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

pub mod status_indicator_container_142 {
    use super::*;
    pub const STATUS_INDICATOR_CONTAINER_142: Panel = Panel {
        name: "lobby_menu_light_6_fla.status_indicator_container_142",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_current", Kind::Reference),
            Field("_percent", Kind::Reference),
            Field("progress_bar", Kind::Reference),
            Field("_total", Kind::Reference),
            Method("set_progress", set_progress),
            Method("set_percent", set_percent),
            Method(
                "__setProp_progress_bar_status_indicator_container_Layer1_0",
                __set_prop_progress_bar_status_indicator_container_layer1_0,
            ),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn set_progress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let current = Number(f64::from(u.int(Value::arg(args, 0))));
        let total = Number(f64::from(u.int(Value::arg(args, 1))));

        if u.compare(current, total, Comparison::Greater) {
            return Ok(Undefined);
        }
        u.set(u.get(this, "_total")?, "visible", Flag(true))?;
        u.set(u.get(this, "_current")?, "visible", Flag(true))?;
        let percent = Number(f64::from(
            u.int(Number(((u.number(current)) / (u.number(total))) * (100.0))),
        ));
        u.set(
            u.get(this, "_percent")?,
            "text",
            u.plus(u.send(percent, "toString", &[])?, u.text("%")),
        )?;
        u.set(u.get(this, "progress_bar")?, "value", percent)?;
        u.set(u.get(this, "progress_bar")?, "progress", Number(0.0))?;
        u.set(
            u.path(this, &["_current", "tx"])?,
            "text",
            u.send(current, "toString", &[])?,
        )?;
        u.set(
            u.get(this, "_current")?,
            "x",
            Number(f64::from(u.int(u.plus(
                Number((u.number(u.path(this, &["progress_bar", "x"])?)) - (3.0)),
                Number(
                    (u.number(u.path(this, &["progress_bar", "width"])?))
                        * ((u.number(u.path(this, &["progress_bar", "value"])?)) / (100.0)),
                ),
            )))),
        )?;
        u.set(
            u.path(this, &["_total", "tx"])?,
            "text",
            u.send(total, "toString", &[])?,
        )?;
        Ok(Undefined)
    }

    fn set_percent(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let percent_value = Number(f64::from(u.int(Value::arg(args, 0))));

        if u.compare(percent_value, Number(100.0), Comparison::Greater) {
            return Ok(Undefined);
        }
        let percent = Number(f64::from(u.int(percent_value)));
        u.set(
            u.get(this, "_percent")?,
            "text",
            u.plus(u.send(percent, "toString", &[])?, u.text("%")),
        )?;

        u.set(u.get(this, "progress_bar")?, "value", percent)?;
        u.set(u.get(this, "progress_bar")?, "progress", Number(0.0))?;
        Ok(Undefined)
    }

    fn __set_prop_progress_bar_status_indicator_container_layer1_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "progress_bar")?,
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

        u.set(u.get(this, "progress_bar")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "progress_bar")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "progress_bar")?, "maximum", Number(100.0))?;
        u.set(u.get(this, "progress_bar")?, "minimum", Number(0.0))?;
        u.set(u.get(this, "progress_bar")?, "value", Number(0.0))?;
        u.set(u.get(this, "progress_bar")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "progress_bar")?,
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

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "_total")?, "visible", Flag(false))?;
        u.set(u.get(this, "_current")?, "visible", Flag(false))?;
        u.send(this, "set_percent", &[Number(0.0)])?;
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
            "__setProp_progress_bar_status_indicator_container_Layer1_0",
            &[],
        )?;
        Ok(Undefined)
    }
}
