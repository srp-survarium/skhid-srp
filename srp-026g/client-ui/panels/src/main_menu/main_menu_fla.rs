use super::*;

pub mod avatar_list_19 {
    use super::*;
    pub const AVATAR_LIST_19: Panel = Panel {
        name: "main_menu_fla.avatarList_19",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btn_cancel", Kind::Reference),
            Field("btn_set", Kind::Reference),
            Field("list", Kind::Reference),
            Method(
                "__setProp_list_avatarList_Layer1_0",
                __set_prop_list_avatar_list_layer1_0,
            ),
            Method(
                "__setProp_btn_set_avatarList_Layer1_0",
                __set_prop_btn_set_avatar_list_layer1_0,
            ),
            Method(
                "__setProp_btn_cancel_avatarList_Layer1_0",
                __set_prop_btn_cancel_avatar_list_layer1_0,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_list_avatar_list_layer1_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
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

        u.set(u.get(this, "list")?, "columnWidth", Number(100.0))?;
        u.set(u.get(this, "list")?, "direction", u.text("vertical"))?;
        u.set(u.get(this, "list")?, "draggable", Flag(false))?;
        u.set(u.get(this, "list")?, "enabled", Flag(true))?;
        u.set(u.get(this, "list")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "list")?, "externalColumnCount", Number(0.0))?;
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
        u.set(u.get(this, "list")?, "scrollBar", u.text("SrvScrollBar"))?;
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

    fn __set_prop_btn_set_avatar_list_layer1_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_set")?,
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

        u.set(u.get(this, "btn_set")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btn_set")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "btn_set")?, "data", u.text(""))?;
        u.set(u.get(this, "btn_set")?, "enabled", Flag(true))?;
        u.set(u.get(this, "btn_set")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "btn_set")?, "focusable", Flag(true))?;
        u.set(u.get(this, "btn_set")?, "label", u.text("OK"))?;
        u.set(u.get(this, "btn_set")?, "selected", Flag(false))?;
        u.set(u.get(this, "btn_set")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btn_set")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_set")?,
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

    fn __set_prop_btn_cancel_avatar_list_layer1_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_cancel")?,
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

        u.set(u.get(this, "btn_cancel")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btn_cancel")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "btn_cancel")?, "data", u.text(""))?;
        u.set(u.get(this, "btn_cancel")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "btn_cancel")?,
            "enableInitCallback",
            Flag(false),
        )?;
        u.set(u.get(this, "btn_cancel")?, "focusable", Flag(true))?;
        u.set(u.get(this, "btn_cancel")?, "label", u.text("Отмена"))?;
        u.set(u.get(this, "btn_cancel")?, "selected", Flag(false))?;
        u.set(u.get(this, "btn_cancel")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btn_cancel")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_cancel")?,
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
        u.send(this, "__setProp_list_avatarList_Layer1_0", &[])?;
        u.send(this, "__setProp_btn_set_avatarList_Layer1_0", &[])?;
        u.send(this, "__setProp_btn_cancel_avatarList_Layer1_0", &[])?;
        Ok(Undefined)
    }
}

pub mod change_flash_animated_35 {
    use super::*;
    pub const CHANGE_FLASH_ANIMATED_35: Panel = Panel {
        name: "main_menu_fla.changeFlashAnimated_35",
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

pub mod main_timeline {
    use super::*;
    pub const MAIN_TIMELINE: Panel = Panel {
        name: "main_menu_fla.MainTimeline",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("btnNormal", Kind::Reference),
            Method(
                "__setProp_btnNormal_Scene1_Layer1_0",
                __set_prop_btn_normal_scene1_layer1_0,
            ),
        ],
        start: None,
        create: Some(build),
    };

    fn __set_prop_btn_normal_scene1_layer1_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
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
        u.send(this, "__setProp_btnNormal_Scene1_Layer1_0", &[])?;
        Ok(Undefined)
    }
}

pub mod mc_screen_br_adjust_37 {
    use super::*;
    pub const MC_SCREEN_BR_ADJUST_37: Panel = Panel {
        name: "main_menu_fla.mc_screen_brAdjust_37",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("background", Kind::Reference),
            Field("btn_set", Kind::Reference),
            Field("slider_gamma", Kind::Reference),
            Method("btn_set_action", btn_set_action),
            Method("setSize", set_size),
            Method(
                "__setProp_btn_set_mc_screen_brAdjust_Layer1_0",
                __set_prop_btn_set_mc_screen_br_adjust_layer1_0,
            ),
            Method("frame1", frame1),
        ],
        start: None,
        create: Some(build),
    };

    fn btn_set_action(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "visible", Flag(false))?;
        u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "setModalClip",
            &[u.cast(u.get(this, "stage")?, u.class("Sprite")?)],
        )?;
        u.set(u.get(this, "stage")?, "focus", u.get(this, "stage")?)?;
        u.send(u.get(this, "parent")?, "removeChild", &[this])?;
        Ok(Undefined)
    }

    fn set_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_width = Number(u.number(Value::arg(args, 0)));
        let new_height = Number(u.number(Value::arg(args, 1)));
        u.set(u.get(this, "background")?, "width", new_width)?;
        u.set(u.get(this, "background")?, "height", new_height)?;
        u.set(
            u.get(this, "slider_gamma")?,
            "y",
            Number((u.number(new_height)) - (43.0)),
        )?;
        u.set(
            u.get(this, "slider_gamma")?,
            "x",
            Number(f64::from(u.int(Number(
                ((u.number(new_width)) / (2.0))
                    - (u.number(u.path(this, &["slider_gamma", "width"])?)),
            )))),
        )?;
        u.set(
            u.get(this, "btn_set")?,
            "y",
            Number((u.number(new_height)) - (43.0)),
        )?;
        u.set(
            u.get(this, "btn_set")?,
            "x",
            Number((u.number(new_width)) - (200.0)),
        )?;
        Ok(Undefined)
    }

    fn __set_prop_btn_set_mc_screen_br_adjust_layer1_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_set")?,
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

        u.set(u.get(this, "btn_set")?, "autoRepeat", Flag(false))?;
        u.set(u.get(this, "btn_set")?, "autoSize", u.text("none"))?;
        u.set(u.get(this, "btn_set")?, "data", u.text(""))?;
        u.set(u.get(this, "btn_set")?, "enabled", Flag(true))?;
        u.set(u.get(this, "btn_set")?, "enableInitCallback", Flag(false))?;
        u.set(u.get(this, "btn_set")?, "focusable", Flag(true))?;
        u.set(u.get(this, "btn_set")?, "label", u.text("Отмена"))?;
        u.set(u.get(this, "btn_set")?, "selected", Flag(false))?;
        u.set(u.get(this, "btn_set")?, "toggle", Flag(false))?;
        u.set(u.get(this, "btn_set")?, "visible", Flag(true))?;
        match (|| -> Reply<Option<Value>> {
            u.put(
                u.get(this, "btn_set")?,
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
        u.send(
            u.get(this, "btn_set")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "btn_set_action")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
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
        u.send(this, "__setProp_btn_set_mc_screen_brAdjust_Layer1_0", &[])?;
        Ok(Undefined)
    }
}

pub mod settings_tabs_15 {
    use super::*;
    pub const SETTINGS_TABS_15: Panel = Panel {
        name: "main_menu_fla.settingsTabs_15",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_ao_q", Kind::Reference),
            Field("_setter_static_allow_statistics", Kind::Reference),
            Field("_setter_static_show_quests", Kind::Reference),
            Field("_setter_invite", Kind::Reference),
            Field("_total_volume", Kind::Reference),
            Field("_select_monitor", Kind::Reference),
            Field("_setter_static_use_seed", Kind::Reference),
            Field("bottomContainer", Kind::Reference),
            Field("_mic_sens", Kind::Reference),
            Field("_sound_volume", Kind::Reference),
            Field("_setter_static_minimap", Kind::Reference),
            Field("_only_friends", Kind::Reference),
            Field("_vsync", Kind::Reference),
            Field("_fullscreen", Kind::Reference),
            Field("_lighting_q", Kind::Reference),
            Field("keysChat", Kind::Reference),
            Field("_setter_inverse_mouse", Kind::Reference),
            Field("_hide_spam", Kind::Reference),
            Field("_ptt", Kind::Reference),
            Field("slider_gamma", Kind::Reference),
            Field("_decorations", Kind::Reference),
            Field("button_default_video", Kind::Reference),
            Field("_fscr_resolution", Kind::Reference),
            Field("_use_mik", Kind::Reference),
            Field("_water_q", Kind::Reference),
            Field("_slider_mouse_sens", Kind::Reference),
            Field("s_quest_propgress", Kind::Reference),
            Field("_slider_quest_alpha", Kind::Reference),
            Field("_no_in_batle", Kind::Reference),
            Field("_sound_сhat", Kind::Reference),
            Field("_game_volume", Kind::Reference),
            Field("_set_censure", Kind::Reference),
            Field("_shadow_q", Kind::Reference),
            Field("_post_process", Kind::Reference),
            Field("_geometry_q", Kind::Reference),
            Field("crossList", Kind::Reference),
            Field("s_friends", Kind::Reference),
            Field("screenAdjust", Kind::Reference),
            Field("_texture_q", Kind::Reference),
            Field("_overall_graphics", Kind::Reference),
            Field("_setter_static_cross", Kind::Reference),
            Field("_slider_fov", Kind::Reference),
            Field("_particples_q", Kind::Reference),
            Field("s_chat_keys", Kind::Reference),
            Field("_filtering", Kind::Reference),
            Field("_antialias", Kind::Reference),
            Field("button_default_controls", Kind::Reference),
            Field("_setter_message", Kind::Reference),
            Field("s_voice_chat", Kind::Reference),
            Field("s_sound_volume", Kind::Reference),
            Field("button_optimal_video", Kind::Reference),
            Field("keysGame", Kind::Reference),
            Field("s_cross", Kind::Reference),
            Field("_motion_blur", Kind::Reference),
            Field("_upload_speed", Kind::Reference),
            Field("_setter_static_minimap_position", Kind::Reference),
            Field("keysLobby", Kind::Reference),
            Field("s_lobby", Kind::Reference),
            Field("__setPropDict", Kind::Reference),
            Field("_ignore", Kind::Boolean),
            Field("_cross", Kind::Reference),
            Field("_object", Kind::Reference),
            Field("i", Kind::Int),
            Field("gamma_option", Kind::Reference),
            Method("setNewCross", set_new_cross),
            Method("showSelect", show_select),
            Method("onStageClick", on_stage_click),
            Method("crossListFO", cross_list_fo),
            Method("callExternal", call_external),
            Method("fdsfsd", fdsfsd),
            Method("showScreenAdjust", show_screen_adjust),
            Method(
                "__setProp__setter_invite_settingsTabs_Layer2_0",
                set_prop_setter_invite_settings_tabs_layer2_0,
            ),
            Method(
                "__setProp__setter_message_settingsTabs_Layer2_0",
                set_prop_setter_message_settings_tabs_layer2_0,
            ),
            Method(
                "__setProp__only_friends_settingsTabs_Layer2_0",
                set_prop_only_friends_settings_tabs_layer2_0,
            ),
            Method(
                "__setProp__no_in_batle_settingsTabs_Layer2_0",
                set_prop_no_in_batle_settings_tabs_layer2_0,
            ),
            Method(
                "__setProp__hide_spam_settingsTabs_Layer2_0",
                set_prop_hide_spam_settings_tabs_layer2_0,
            ),
            Method(
                "__setProp__setter_static_cross_settingsTabs_Layer2_0",
                set_prop_setter_static_cross_settings_tabs_layer2_0,
            ),
            Method(
                "__setProp__setter_static_minimap_position_settingsTabs_Layer2_0",
                set_prop_setter_static_minimap_position_settings_tabs_layer2_0,
            ),
            Method(
                "__setProp__setter_static_use_seed_settingsTabs_Layer2_0",
                set_prop_setter_static_use_seed_settings_tabs_layer2_0,
            ),
            Method(
                "__setProp__setter_static_allow_statistics_settingsTabs_Layer2_0",
                set_prop_setter_static_allow_statistics_settings_tabs_layer2_0,
            ),
            Method(
                "__setProp_keysLobby_settingsTabs_Layer2_1",
                __set_prop_keys_lobby_settings_tabs_layer2_1,
            ),
            Method(
                "__setProp_keysChat_settingsTabs_Layer2_1",
                __set_prop_keys_chat_settings_tabs_layer2_1,
            ),
            Method(
                "__setProp_keysGame_settingsTabs_Layer2_1",
                __set_prop_keys_game_settings_tabs_layer2_1,
            ),
            Method(
                "__setProp__fscr_resolution_settingsTabs_Layer2_2",
                set_prop_fscr_resolution_settings_tabs_layer2_2,
            ),
            Method(
                "__setProp_button_optimal_video_settingsTabs_Layer2_2",
                __set_prop_button_optimal_video_settings_tabs_layer2_2,
            ),
            Method(
                "__setProp__select_monitor_settingsTabs_Layer2_2",
                set_prop_select_monitor_settings_tabs_layer2_2,
            ),
            Method(
                "__setProp__use_mik_settingsTabs_Layer2_3",
                set_prop_use_mik_settings_tabs_layer2_3,
            ),
            Method(
                "__setProp__ptt_settingsTabs_Layer2_3",
                set_prop_ptt_settings_tabs_layer2_3,
            ),
            Method("frame1", frame1),
            Method("frame2", frame2),
            Method("frame3", frame3),
            Method("frame4", frame4),
        ],
        start: None,
        create: Some(build),
    };

    fn set_new_cross(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let list = u.path(this, &["crossList", "list"])?;
        _ = u.send(
            list,
            "getRendererAt",
            &[
                u.get(list, "selectedIndex")?,
                u.get(list, "scrollPosition")?,
            ],
        )?;
        u.send(this, "showSelect", &[Null])?;
        Ok(Undefined)
    }

    fn show_select(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_ignore")?) {
            u.set(this, "_ignore", Flag(false))?;
            return Ok(Undefined);
        }

        Ok(Undefined)
    }

    fn on_stage_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "onStageClick")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn cross_list_fo(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "onStageClick")?,
            ],
        )?;
        if (u.get(event, "relatedObject")?.missing())
            || (!(u.truth(u.send(
                u.get(this, "crossList")?,
                "contains",
                &[u.get(event, "relatedObject")?],
            )?)))
        {
            u.send(this, "showSelect", &[])?;
        }
        Ok(Undefined)
    }

    fn call_external(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.path(event, &["target", "name"])?],
        )?;
        Ok(Undefined)
    }

    fn fdsfsd(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.path(this, &["screenAdjust", "visible"])?)) {
            u.set(u.get(this, "parent")?, "visible", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn show_screen_adjust(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.path(this, &["screenAdjust", "btn_set"])?,
            "label",
            u.send(
                u.class("survarium.menu.Settings")?,
                "get_label",
                &[u.text("button_ok")],
            )?,
        )?;
        _ = u.send(
            this,
            "localToGlobal",
            &[u.construct(u.class("Point")?, &[u.get(this, "x")?, u.get(this, "y")?])?],
        )?;
        u.set(u.get(this, "screenAdjust")?, "visible", Flag(true))?;
        u.send(
            u.get(this, "screenAdjust")?,
            "setSize",
            &[
                u.path(this, &["stage", "stageWidth"])?,
                u.path(this, &["stage", "stageHeight"])?,
            ],
        )?;
        u.set(u.get(this, "parent")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "stage")?,
            "addChild",
            &[u.get(this, "screenAdjust")?],
        )?;
        u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "setModalClip",
            &[u.get(this, "screenAdjust")?],
        )?;
        Ok(Undefined)
    }

    fn set_prop_setter_invite_settings_tabs_layer2_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_invite")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_setter_invite")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_invite")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_invite")?,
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

            u.set(u.get(this, "_setter_invite")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "_setter_invite")?, "data", u.text(""))?;
            u.set(u.get(this, "_setter_invite")?, "enabled", Flag(false))?;
            u.set(
                u.get(this, "_setter_invite")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "_setter_invite")?, "focusable", Flag(true))?;
            u.set(u.get(this, "_setter_invite")?, "label", u.text(""))?;
            u.set(u.get(this, "_setter_invite")?, "selected", Flag(false))?;
            u.set(u.get(this, "_setter_invite")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_invite")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_setter_message_settings_tabs_layer2_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_message")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_setter_message")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_message")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_message")?,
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

            u.set(u.get(this, "_setter_message")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "_setter_message")?, "data", u.text(""))?;
            u.set(u.get(this, "_setter_message")?, "enabled", Flag(false))?;
            u.set(
                u.get(this, "_setter_message")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "_setter_message")?, "focusable", Flag(false))?;
            u.set(u.get(this, "_setter_message")?, "label", u.text(""))?;
            u.set(u.get(this, "_setter_message")?, "selected", Flag(false))?;
            u.set(u.get(this, "_setter_message")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_message")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_only_friends_settings_tabs_layer2_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "_only_friends")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_only_friends")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_only_friends")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_only_friends")?,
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

            u.set(u.get(this, "_only_friends")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "_only_friends")?, "data", u.text(""))?;
            u.set(u.get(this, "_only_friends")?, "enabled", Flag(false))?;
            u.set(
                u.get(this, "_only_friends")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "_only_friends")?, "focusable", Flag(true))?;
            u.set(u.get(this, "_only_friends")?, "label", u.text(""))?;
            u.set(u.get(this, "_only_friends")?, "selected", Flag(false))?;
            u.set(u.get(this, "_only_friends")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_only_friends")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_no_in_batle_settings_tabs_layer2_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "_no_in_batle")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_no_in_batle")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_no_in_batle")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_no_in_batle")?,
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

            u.set(u.get(this, "_no_in_batle")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "_no_in_batle")?, "data", u.text(""))?;
            u.set(u.get(this, "_no_in_batle")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "_no_in_batle")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "_no_in_batle")?, "focusable", Flag(true))?;
            u.set(u.get(this, "_no_in_batle")?, "label", u.text(""))?;
            u.set(u.get(this, "_no_in_batle")?, "selected", Flag(false))?;
            u.set(u.get(this, "_no_in_batle")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_no_in_batle")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_hide_spam_settings_tabs_layer2_0(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "_hide_spam")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_hide_spam")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_hide_spam")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_hide_spam")?,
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

            u.set(u.get(this, "_hide_spam")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "_hide_spam")?, "data", u.text(""))?;
            u.set(u.get(this, "_hide_spam")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "_hide_spam")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "_hide_spam")?, "focusable", Flag(true))?;
            u.set(u.get(this, "_hide_spam")?, "label", u.text(""))?;
            u.set(u.get(this, "_hide_spam")?, "selected", Flag(false))?;
            u.set(u.get(this, "_hide_spam")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_hide_spam")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_setter_static_cross_settings_tabs_layer2_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_static_cross")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_setter_static_cross")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_static_cross")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_static_cross")?,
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
                u.get(this, "_setter_static_cross")?,
                "autoSize",
                u.text("none"),
            )?;
            u.set(u.get(this, "_setter_static_cross")?, "data", u.text(""))?;
            u.set(u.get(this, "_setter_static_cross")?, "enabled", Flag(false))?;
            u.set(
                u.get(this, "_setter_static_cross")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(
                u.get(this, "_setter_static_cross")?,
                "focusable",
                Flag(true),
            )?;
            u.set(u.get(this, "_setter_static_cross")?, "label", u.text(""))?;
            u.set(
                u.get(this, "_setter_static_cross")?,
                "selected",
                Flag(false),
            )?;
            u.set(u.get(this, "_setter_static_cross")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_static_cross")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_setter_static_minimap_position_settings_tabs_layer2_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_static_minimap_position")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_setter_static_minimap_position")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_static_minimap_position")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_static_minimap_position")?,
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
                u.get(this, "_setter_static_minimap_position")?,
                "autoSize",
                u.text("none"),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "dropdown",
                u.text("OptionScrollingList"),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "enabled",
                Flag(true),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "focusable",
                Flag(true),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "itemRenderer",
                u.text("OptionsListRenderer"),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "menuDirection",
                u.text("down"),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "menuMargin",
                Number(0.0),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "inspectableMenuOffset",
                u.record(&[
                    ("top", Number(4.0)),
                    ("right", Number(0.0)),
                    ("bottom", Number(0.0)),
                    ("left", Number(0.0)),
                ]),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "inspectableMenuPadding",
                u.record(&[
                    ("top", Number(5.0)),
                    ("right", Number(1.0)),
                    ("bottom", Number(5.0)),
                    ("left", Number(1.0)),
                ]),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "menuRowCount",
                Number(10.0),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "menuRowsFixed",
                Flag(false),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "menuWidth",
                Number(184.0),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "menuWrapping",
                u.text("normal"),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "scrollBar",
                u.text(""),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "inspectableThumbOffset",
                u.record(&[("top", Number(0.0)), ("bottom", Number(0.0))]),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "tooltipRendererName",
                u.text(""),
            )?;
            u.set(
                u.get(this, "_setter_static_minimap_position")?,
                "visible",
                Flag(true),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_static_minimap_position")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_setter_static_use_seed_settings_tabs_layer2_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_static_use_seed")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_setter_static_use_seed")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_static_use_seed")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_static_use_seed")?,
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
                u.get(this, "_setter_static_use_seed")?,
                "autoSize",
                u.text("center"),
            )?;
            u.set(u.get(this, "_setter_static_use_seed")?, "data", u.text(""))?;
            u.set(
                u.get(this, "_setter_static_use_seed")?,
                "enabled",
                Flag(true),
            )?;
            u.set(
                u.get(this, "_setter_static_use_seed")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(
                u.get(this, "_setter_static_use_seed")?,
                "focusable",
                Flag(true),
            )?;
            u.set(
                u.get(this, "_setter_static_use_seed")?,
                "label",
                u.text("defaultLabelIsSuperLongOrEvenBigger"),
            )?;
            u.set(
                u.get(this, "_setter_static_use_seed")?,
                "selected",
                Flag(false),
            )?;
            u.set(
                u.get(this, "_setter_static_use_seed")?,
                "visible",
                Flag(false),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_static_use_seed")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_setter_static_allow_statistics_settings_tabs_layer2_0(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_static_allow_statistics")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_setter_static_allow_statistics")?,
                )?))),
                Number(1.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_setter_static_allow_statistics")?,
                Number(1.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_static_allow_statistics")?,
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
                u.get(this, "_setter_static_allow_statistics")?,
                "autoSize",
                u.text("center"),
            )?;
            u.set(
                u.get(this, "_setter_static_allow_statistics")?,
                "data",
                u.text(""),
            )?;
            u.set(
                u.get(this, "_setter_static_allow_statistics")?,
                "enabled",
                Flag(true),
            )?;
            u.set(
                u.get(this, "_setter_static_allow_statistics")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(
                u.get(this, "_setter_static_allow_statistics")?,
                "focusable",
                Flag(true),
            )?;
            u.set(
                u.get(this, "_setter_static_allow_statistics")?,
                "label",
                u.text("defaultLabelIsSuperLongOrEvenBigger"),
            )?;
            u.set(
                u.get(this, "_setter_static_allow_statistics")?,
                "selected",
                Flag(false),
            )?;
            u.set(
                u.get(this, "_setter_static_allow_statistics")?,
                "visible",
                Flag(false),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_setter_static_allow_statistics")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_keys_lobby_settings_tabs_layer2_1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "keysLobby")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "keysLobby")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "keysLobby")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "keysLobby")?,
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

            u.set(u.get(this, "keysLobby")?, "columnWidth", Number(279.0))?;
            u.set(u.get(this, "keysLobby")?, "direction", u.text("vertical"))?;
            u.set(u.get(this, "keysLobby")?, "enabled", Flag(true))?;
            u.set(u.get(this, "keysLobby")?, "enableInitCallback", Flag(false))?;
            u.set(
                u.get(this, "keysLobby")?,
                "externalColumnCount",
                Number(0.0),
            )?;
            u.set(u.get(this, "keysLobby")?, "focusable", Flag(true))?;
            u.set(
                u.get(this, "keysLobby")?,
                "itemRendererName",
                u.text("SrvBindKeyListRender"),
            )?;
            u.set(
                u.get(this, "keysLobby")?,
                "itemRendererInstanceName",
                u.text(""),
            )?;
            u.set(u.get(this, "keysLobby")?, "margin", Number(0.0))?;
            u.set(u.get(this, "keysLobby")?, "noIndexOnLostFocus", Flag(true))?;
            u.set(
                u.get(this, "keysLobby")?,
                "inspectablePadding",
                u.record(&[
                    ("top", Number(0.0)),
                    ("right", Number(0.0)),
                    ("bottom", Number(0.0)),
                    ("left", Number(0.0)),
                ]),
            )?;
            u.set(u.get(this, "keysLobby")?, "rowHeight", Number(30.0))?;
            u.set(u.get(this, "keysLobby")?, "scrollBar", u.text(""))?;
            u.set(u.get(this, "keysLobby")?, "visible", Flag(true))?;
            u.set(u.get(this, "keysLobby")?, "wrapping", u.text("normal"))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "keysLobby")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_keys_chat_settings_tabs_layer2_1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "keysChat")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "keysChat")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "keysChat")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "keysChat")?,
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

            u.set(u.get(this, "keysChat")?, "columnWidth", Number(279.0))?;
            u.set(u.get(this, "keysChat")?, "direction", u.text("vertical"))?;
            u.set(u.get(this, "keysChat")?, "enabled", Flag(true))?;
            u.set(u.get(this, "keysChat")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "keysChat")?, "externalColumnCount", Number(0.0))?;
            u.set(u.get(this, "keysChat")?, "focusable", Flag(true))?;
            u.set(
                u.get(this, "keysChat")?,
                "itemRendererName",
                u.text("SrvBindKeyListRender"),
            )?;
            u.set(
                u.get(this, "keysChat")?,
                "itemRendererInstanceName",
                u.text(""),
            )?;
            u.set(u.get(this, "keysChat")?, "margin", Number(0.0))?;
            u.set(u.get(this, "keysChat")?, "noIndexOnLostFocus", Flag(true))?;
            u.set(
                u.get(this, "keysChat")?,
                "inspectablePadding",
                u.record(&[
                    ("top", Number(0.0)),
                    ("right", Number(0.0)),
                    ("bottom", Number(0.0)),
                    ("left", Number(0.0)),
                ]),
            )?;
            u.set(u.get(this, "keysChat")?, "rowHeight", Number(30.0))?;
            u.set(u.get(this, "keysChat")?, "scrollBar", u.text(""))?;
            u.set(u.get(this, "keysChat")?, "visible", Flag(true))?;
            u.set(u.get(this, "keysChat")?, "wrapping", u.text("normal"))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "keysChat")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_keys_game_settings_tabs_layer2_1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "keysGame")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "keysGame")?,
                )?))),
                Number(2.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "keysGame")?,
                Number(2.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "keysGame")?,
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

            u.set(u.get(this, "keysGame")?, "columnWidth", Number(270.0))?;
            u.set(u.get(this, "keysGame")?, "direction", u.text("vertical"))?;
            u.set(u.get(this, "keysGame")?, "enabled", Flag(true))?;
            u.set(u.get(this, "keysGame")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "keysGame")?, "externalColumnCount", Number(0.0))?;
            u.set(u.get(this, "keysGame")?, "focusable", Flag(true))?;
            u.set(
                u.get(this, "keysGame")?,
                "itemRendererName",
                u.text("SrvBindKeyListRender"),
            )?;
            u.set(
                u.get(this, "keysGame")?,
                "itemRendererInstanceName",
                u.text(""),
            )?;
            u.set(u.get(this, "keysGame")?, "margin", Number(0.0))?;
            u.set(u.get(this, "keysGame")?, "noIndexOnLostFocus", Flag(true))?;
            u.set(
                u.get(this, "keysGame")?,
                "inspectablePadding",
                u.record(&[
                    ("top", Number(0.0)),
                    ("right", Number(0.0)),
                    ("bottom", Number(0.0)),
                    ("left", Number(0.0)),
                ]),
            )?;
            u.set(u.get(this, "keysGame")?, "rowHeight", Number(30.0))?;
            u.set(
                u.get(this, "keysGame")?,
                "scrollBar",
                u.text("SrvScrollBar"),
            )?;
            u.set(u.get(this, "keysGame")?, "visible", Flag(true))?;
            u.set(u.get(this, "keysGame")?, "wrapping", u.text("normal"))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "keysGame")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_fscr_resolution_settings_tabs_layer2_2(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "_fscr_resolution")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_fscr_resolution")?,
                )?))),
                Number(3.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_fscr_resolution")?,
                Number(3.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_fscr_resolution")?,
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

            u.set(u.get(this, "_fscr_resolution")?, "cyclic", Flag(true))?;
            u.set(u.get(this, "_fscr_resolution")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "_fscr_resolution")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "_fscr_resolution")?, "focusable", Flag(true))?;
            u.set(u.get(this, "_fscr_resolution")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_fscr_resolution")?,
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
        }
        Ok(Undefined)
    }

    fn __set_prop_button_optimal_video_settings_tabs_layer2_2(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "button_optimal_video")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "button_optimal_video")?,
                )?))),
                Number(3.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "button_optimal_video")?,
                Number(3.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "button_optimal_video")?,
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
                u.get(this, "button_optimal_video")?,
                "autoRepeat",
                Flag(false),
            )?;
            u.set(
                u.get(this, "button_optimal_video")?,
                "autoSize",
                u.text("none"),
            )?;
            u.set(u.get(this, "button_optimal_video")?, "data", u.text(""))?;
            u.set(u.get(this, "button_optimal_video")?, "enabled", Flag(false))?;
            u.set(
                u.get(this, "button_optimal_video")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(
                u.get(this, "button_optimal_video")?,
                "focusable",
                Flag(true),
            )?;
            u.set(u.get(this, "button_optimal_video")?, "label", u.text(""))?;
            u.set(
                u.get(this, "button_optimal_video")?,
                "selected",
                Flag(false),
            )?;
            u.set(u.get(this, "button_optimal_video")?, "toggle", Flag(false))?;
            u.set(u.get(this, "button_optimal_video")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "button_optimal_video")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_select_monitor_settings_tabs_layer2_2(
        u: &dyn Ui,
        this: Value,
        _: &[Value],
    ) -> Reply {
        if (u
            .at(
                u.get(this, "__setPropDict")?,
                u.get(this, "_select_monitor")?,
            )?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_select_monitor")?,
                )?))),
                Number(3.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_select_monitor")?,
                Number(3.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_select_monitor")?,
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

            u.set(u.get(this, "_select_monitor")?, "autoSize", u.text("none"))?;
            u.set(
                u.get(this, "_select_monitor")?,
                "dropdown",
                u.text("OptionScrollingList"),
            )?;
            u.set(u.get(this, "_select_monitor")?, "enabled", Flag(true))?;
            u.set(
                u.get(this, "_select_monitor")?,
                "enableInitCallback",
                Flag(false),
            )?;
            u.set(u.get(this, "_select_monitor")?, "focusable", Flag(true))?;
            u.set(
                u.get(this, "_select_monitor")?,
                "itemRenderer",
                u.text("OptionsListRenderer"),
            )?;
            u.set(
                u.get(this, "_select_monitor")?,
                "menuDirection",
                u.text("down"),
            )?;
            u.set(u.get(this, "_select_monitor")?, "menuMargin", Number(0.0))?;
            u.set(
                u.get(this, "_select_monitor")?,
                "inspectableMenuOffset",
                u.record(&[
                    ("top", Number(4.0)),
                    ("right", Number(0.0)),
                    ("bottom", Number(0.0)),
                    ("left", Number(162.0)),
                ]),
            )?;
            u.set(
                u.get(this, "_select_monitor")?,
                "inspectableMenuPadding",
                u.record(&[
                    ("top", Number(5.0)),
                    ("right", Number(1.0)),
                    ("bottom", Number(5.0)),
                    ("left", Number(1.0)),
                ]),
            )?;
            u.set(
                u.get(this, "_select_monitor")?,
                "menuRowCount",
                Number(10.0),
            )?;
            u.set(
                u.get(this, "_select_monitor")?,
                "menuRowsFixed",
                Flag(false),
            )?;
            u.set(u.get(this, "_select_monitor")?, "menuWidth", Number(184.0))?;
            u.set(
                u.get(this, "_select_monitor")?,
                "menuWrapping",
                u.text("normal"),
            )?;
            u.set(u.get(this, "_select_monitor")?, "scrollBar", u.text(""))?;
            u.set(
                u.get(this, "_select_monitor")?,
                "inspectableThumbOffset",
                u.record(&[("top", Number(0.0)), ("bottom", Number(0.0))]),
            )?;
            u.set(
                u.get(this, "_select_monitor")?,
                "tooltipRendererName",
                u.text(""),
            )?;
            u.set(u.get(this, "_select_monitor")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_select_monitor")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_use_mik_settings_tabs_layer2_3(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "_use_mik")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(u.at(
                    u.get(this, "__setPropDict")?,
                    u.get(this, "_use_mik")?,
                )?))),
                Number(4.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_use_mik")?,
                Number(4.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_use_mik")?,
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

            u.set(u.get(this, "_use_mik")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "_use_mik")?, "data", u.text(""))?;
            u.set(u.get(this, "_use_mik")?, "enabled", Flag(true))?;
            u.set(u.get(this, "_use_mik")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "_use_mik")?, "focusable", Flag(true))?;
            u.set(u.get(this, "_use_mik")?, "label", u.text(""))?;
            u.set(u.get(this, "_use_mik")?, "selected", Flag(false))?;
            u.set(u.get(this, "_use_mik")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_use_mik")?,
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
        }
        Ok(Undefined)
    }

    fn set_prop_ptt_settings_tabs_layer2_3(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u
            .at(u.get(this, "__setPropDict")?, u.get(this, "_ptt")?)?
            .missing())
            || (!u.equals(
                Number(f64::from(u.int(
                    u.at(u.get(this, "__setPropDict")?, u.get(this, "_ptt")?)?,
                ))),
                Number(4.0),
            ))
        {
            u.put(
                u.get(this, "__setPropDict")?,
                u.get(this, "_ptt")?,
                Number(4.0),
            )?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_ptt")?,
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

            u.set(u.get(this, "_ptt")?, "autoSize", u.text("none"))?;
            u.set(u.get(this, "_ptt")?, "data", u.text(""))?;
            u.set(u.get(this, "_ptt")?, "enabled", Flag(false))?;
            u.set(u.get(this, "_ptt")?, "enableInitCallback", Flag(false))?;
            u.set(u.get(this, "_ptt")?, "focusable", Flag(true))?;
            u.set(u.get(this, "_ptt")?, "label", u.text(""))?;
            u.set(u.get(this, "_ptt")?, "selected", Flag(false))?;
            u.set(u.get(this, "_ptt")?, "visible", Flag(true))?;
            match (|| -> Reply<Option<Value>> {
                u.put(
                    u.get(this, "_ptt")?,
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
        }
        Ok(Undefined)
    }

    fn frame1(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "__setProp__setter_static_allow_statistics_settingsTabs_Layer2_0",
            &[],
        )?;
        u.send(
            this,
            "__setProp__setter_static_use_seed_settingsTabs_Layer2_0",
            &[],
        )?;
        u.send(
            this,
            "__setProp__setter_static_minimap_position_settingsTabs_Layer2_0",
            &[],
        )?;
        u.send(
            this,
            "__setProp__setter_static_cross_settingsTabs_Layer2_0",
            &[],
        )?;
        u.send(this, "__setProp__hide_spam_settingsTabs_Layer2_0", &[])?;
        u.send(this, "__setProp__no_in_batle_settingsTabs_Layer2_0", &[])?;
        u.send(this, "__setProp__only_friends_settingsTabs_Layer2_0", &[])?;
        u.send(this, "__setProp__setter_message_settingsTabs_Layer2_0", &[])?;
        u.send(this, "__setProp__setter_invite_settingsTabs_Layer2_0", &[])?;
        u.set(u.get(this, "_upload_speed")?, "visible", Flag(false))?;
        u.send(this, "stop", &[])?;
        u.set(this, "_ignore", Flag(false))?;
        u.set(this, "_cross", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "i", Number(0.0))?;

        while u.compare(u.get(this, "i")?, Number(10.0), Comparison::Less) {
            u.iteration()?;
            u.set(this, "i", Number((u.number(u.get(this, "i")?)) + 1.0))?;
        }
        Ok(Undefined)
    }

    fn frame2(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "__setProp_keysGame_settingsTabs_Layer2_1", &[])?;
        u.send(this, "__setProp_keysChat_settingsTabs_Layer2_1", &[])?;
        u.send(this, "__setProp_keysLobby_settingsTabs_Layer2_1", &[])?;
        u.send(
            u.get(this, "button_default_controls")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "callExternal")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn frame3(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "__setProp__select_monitor_settingsTabs_Layer2_2", &[])?;
        u.send(
            this,
            "__setProp_button_optimal_video_settingsTabs_Layer2_2",
            &[],
        )?;
        u.send(
            this,
            "__setProp__fscr_resolution_settingsTabs_Layer2_2",
            &[],
        )?;
        u.set(this, "gamma_option", u.get(this, "slider_gamma")?)?;
        u.set(u.get(this, "screenAdjust")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "screenAdjust")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "fdsfsd")?,
            ],
        )?;
        u.send(
            u.get(this, "button_optimal_video")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "callExternal")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "button_default_video")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "callExternal")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn frame4(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "__setProp__ptt_settingsTabs_Layer2_3", &[])?;
        u.send(this, "__setProp__use_mik_settingsTabs_Layer2_3", &[])?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "__setPropDict",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.base_init(this, "MovieClip", &[])?;
        u.send(
            this,
            "addFrameScript",
            &[
                Number(0.0),
                u.get(this, "frame1")?,
                Number(1.0),
                u.get(this, "frame2")?,
                Number(2.0),
                u.get(this, "frame3")?,
                Number(3.0),
                u.get(this, "frame4")?,
            ],
        )?;
        Ok(Undefined)
    }
}
