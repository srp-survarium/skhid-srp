use super::*;

pub mod chat_panel {
    use super::*;
    pub const CHAT: Panel = Panel {
        name: "survarium.chat.Chat",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("TIME", Kind::String),
            Field("PLAYER", Kind::String),
            Field("PLAYER_TEXT", Kind::String),
            Field("NICKNAME", Kind::String),
            Field("NICKNAME_SQUAD", Kind::String),
            Field("PRIVATE_CHANNELS", Kind::Reference),
            Method("indexOfTab", index_of_tab),
        ],
        instance: &[
            Field("ignoreFocus", Kind::Boolean),
            Field("send_function", Kind::Reference),
            Field("text_inpput", Kind::Reference),
            Field("_messages", Kind::Reference),
            Field("_channels", Kind::Reference),
            Field("_activeMode", Kind::Uint),
            Field("_activeTab", Kind::Int),
            Field("_style", Kind::Reference),
            Field("_data", Kind::Reference),
            Field("_given", Kind::Reference),
            Field("_isTyping", Kind::Boolean),
            Field("_nline", Kind::String),
            Read("width", get_width),
            Read("height", get_height),
            Write("width", set_width),
            Write("height", set_height),
            Method("focusTab", focus_tab),
            Method("addTab", add_tab),
            Method("hasTab", has_tab),
            Method("removeTab", remove_tab),
            Method("offers", offers),
            Method("offerTabs", offer_tabs),
            Method("got_message", got_message),
            Method("clearChannel", clear_channel),
            Method("activeTabId", active_tab_id),
            Method("setNewAdress", set_new_adress),
            Method("srartMessage", srart_message),
            Method("setLocalPlayer", set_local_player),
            Method("setData", set_data),
            Method("submitText", submit_text),
            Method("set_focus_handler", set_focus_handler),
            Method("updateChatSize", update_chat_size),
            Method("checkLenght", check_lenght),
            Method("get_styled_text", get_styled_text),
            Method("addMessage", add_message),
            Method("setStyleSheet", set_style_sheet),
            Method("invalidateChatData", invalidate_chat_data),
            Method("configUI", config_ui),
            Method("findAppropriateTab", find_appropriate_tab),
            Method("size", size),
            Method("goFakeMessage", go_fake_message),
            Method("sendText", send_text),
            Method("linked", linked),
            Method("clearTabs", clear_tabs),
            Method("styledChar", styled_char),
            Method("styled", styled),
            Method("getColor", get_color),
            Method("checkInputKeyForSubmit", check_input_key_for_submit),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "width",
        )?)))
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(
            this,
            "scaleform.clik.core.UIComponent",
            "height",
        )?)))
    }

    fn set_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "updateChatSize", &[])?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn set_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn focus_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.get(
                u.at(
                    u.path(this, &["_data", "tabs"])?,
                    u.get(this, "_activeMode")?,
                )?,
                "length",
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            if u.equals(
                u.get(
                    u.at(
                        u.at(
                            u.path(this, &["_data", "tabs"])?,
                            u.get(this, "_activeMode")?,
                        )?,
                        i,
                    )?,
                    "id",
                )?,
                id,
            ) {
                u.set(this, "_activeTab", i)?;
                return Ok(Undefined);
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(this, "_activeTab", Number(-1.0))?;
        Ok(Undefined)
    }

    fn add_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);

        if u.get(data, "tabs_group_id")?.missing() {
            u.set(data, "tabs_group_id", u.get(this, "_activeMode")?)?;
        }
        if !(u.truth(u.at(u.get(this, "_given")?, u.get(data, "tabs_group_id")?)?)) {
            u.put(
                u.get(this, "_given")?,
                u.get(data, "tabs_group_id")?,
                u.construct(u.class("Array")?, &[])?,
            )?;
        }
        if !(u.truth(u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(data, "tabs_group_id")?,
        )?)) {
            u.put(
                u.path(this, &["_data", "tabs"])?,
                u.get(data, "tabs_group_id")?,
                u.construct(u.class("Array")?, &[])?,
            )?;
        }
        if u.truth(u.send(this, "hasTab", &[u.get(data, "id")?])?) {
            return Ok(Undefined);
        }
        u.put(u.get(this, "_messages")?, u.get(data, "id")?, u.text(""))?;
        let tab = u.record(&[
            ("id", u.get(data, "id")?),
            ("channels", u.get(data, "channels")?),
            ("name", u.get(data, "name")?),
            ("icon", u.get(data, "channel_to_send")?),
            ("closable", u.get(data, "closable")?),
            ("channel_to_send", u.get(data, "channel_to_send")?),
            ("index", u.plus(u.get(data, "id")?, Number(1.0))),
            ("bool_save_history", u.get(data, "save_history")?),
            ("tabs_group_id", u.get(data, "tabs_group_id")?),
        ]);
        u.send(
            u.at(u.get(this, "_given")?, u.get(data, "tabs_group_id")?)?,
            "push",
            &[tab],
        )?;
        if u.truth(u.send(this, "offers", &[tab])?) {
            u.send(
                u.at(
                    u.path(this, &["_data", "tabs"])?,
                    u.get(data, "tabs_group_id")?,
                )?,
                "push",
                &[tab],
            )?;
        }
        u.send(this, "invalidateChatData", &[])?;
        Ok(Undefined)
    }

    fn has_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut j = Number(0.0);

        while u.compare(j, u.path(this, &["_given", "length"])?, Comparison::Less) {
            u.iteration()?;
            if !u.equals(
                u.send(
                    u.class("survarium.chat.Chat")?,
                    "indexOfTab",
                    &[u.at(u.get(this, "_given")?, j)?, id],
                )?,
                Number(-1.0),
            ) {
                return Ok(Flag(true));
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn remove_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut at: Value;
        let mut j = Number(0.0);

        while u.compare(j, u.path(this, &["_given", "length"])?, Comparison::Less) {
            u.iteration()?;
            at = Number(f64::from(u.int(u.send(
                u.class("survarium.chat.Chat")?,
                "indexOfTab",
                &[u.at(u.get(this, "_given")?, j)?, id],
            )?)));
            if !u.equals(at, Number(-1.0)) {
                u.send(this, "clearChannel", &[id])?;
                u.send(
                    u.cast(u.at(u.get(this, "_given")?, j)?, u.class("Array")?),
                    "splice",
                    &[at, Number(1.0)],
                )?;
                at = Number(f64::from(u.int(u.send(
                    u.class("survarium.chat.Chat")?,
                    "indexOfTab",
                    &[u.at(u.path(this, &["_data", "tabs"])?, j)?, id],
                )?)));
                if !u.equals(at, Number(-1.0)) {
                    u.send(
                        u.cast(
                            u.at(u.path(this, &["_data", "tabs"])?, j)?,
                            u.class("Array")?,
                        ),
                        "splice",
                        &[at, Number(1.0)],
                    )?;
                }
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        u.send(this, "invalidateChatData", &[])?;
        Ok(Undefined)
    }

    fn index_of_tab(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let tabs = Value::arg(args, 0);
        let id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let mut i = Number(0.0);

        while (u.truth(tabs)) && (u.compare(i, u.get(tabs, "length")?, Comparison::Less)) {
            u.iteration()?;
            if u.equals(u.get(u.at(tabs, i)?, "id")?, id) {
                return Ok(Number(f64::from(u.int(i))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(Number(-1.0)))))
    }

    fn offers(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(true))
    }

    fn offer_tabs(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        let mut group = u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?;
        let active = if (u.truth(group)) && (!u.equals(u.get(this, "_activeTab")?, Number(-1.0))) {
            u.at(group, u.get(this, "_activeTab")?)?
        } else {
            Null
        };
        let mut j = Number(0.0);

        while u.compare(j, u.path(this, &["_given", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.truth(u.at(u.get(this, "_given")?, j)?) {
                u.put(
                    u.path(this, &["_data", "tabs"])?,
                    j,
                    u.construct(u.class("Array")?, &[])?,
                )?;
                i = Number(0.0);

                while u.compare(
                    i,
                    u.get(u.at(u.get(this, "_given")?, j)?, "length")?,
                    Comparison::Less,
                ) {
                    u.iteration()?;
                    if u.truth(u.send(
                        this,
                        "offers",
                        &[u.at(u.at(u.get(this, "_given")?, j)?, i)?],
                    )?) {
                        u.send(
                            u.at(u.path(this, &["_data", "tabs"])?, j)?,
                            "push",
                            &[u.at(u.at(u.get(this, "_given")?, j)?, i)?],
                        )?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        group = u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?;
        u.set(
            this,
            "_activeTab",
            if (u.truth(group)) && (u.truth(active)) {
                u.send(
                    u.class("Math")?,
                    "max",
                    &[Number(0.0), u.send(group, "indexOf", &[active])?],
                )?
            } else {
                Number(0.0)
            },
        )?;
        u.send(this, "invalidateChatData", &[])?;
        Ok(Undefined)
    }

    fn got_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut j: Value;
        let mut i: Value;
        let v_date = u.construct(u.class("Date")?, &[])?;
        u.set(
            value,
            "time",
            u.add(&[
                u.text(""),
                u.send(
                    u.class("survarium.Util")?,
                    "getZeroString",
                    &[u.send(v_date, "getHours", &[])?],
                )?,
                u.text(":"),
                u.send(
                    u.class("survarium.Util")?,
                    "getZeroString",
                    &[u.send(v_date, "getMinutes", &[])?],
                )?,
                u.text(":"),
                u.send(
                    u.class("survarium.Util")?,
                    "getZeroString",
                    &[u.send(v_date, "getSeconds", &[])?],
                )?,
                u.text(" "),
            ]),
        )?;
        let v_final_text = u.coerce(u.send(this, "get_styled_text", &[value])?, Kind::String);
        _ = Number(f64::from(u.int(u.get(
            u.at(
                u.at(
                    u.path(this, &["_data", "tabs"])?,
                    u.get(this, "_activeMode")?,
                )?,
                if !u.equals(u.get(this, "_activeTab")?, Number(-1.0)) {
                    u.get(this, "_activeTab")?
                } else {
                    Number(0.0)
                },
            )?,
            "id",
        )?)));
        let mut k = Number(0.0);

        while u.compare(
            k,
            u.path(this, &["_data", "tabs", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            j = Number(0.0);

            while u.compare(
                j,
                u.get(u.at(u.path(this, &["_data", "tabs"])?, k)?, "length")?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if !u.get(value, "tab_id")?.missing() {
                    if u.equals(
                        u.get(u.at(u.at(u.path(this, &["_data", "tabs"])?, k)?, j)?, "id")?,
                        u.get(value, "tab_id")?,
                    ) {
                        {
                            let target_obj = u.get(this, "_messages")?;
                            let key_at =
                                u.get(u.at(u.at(u.path(this, &["_data", "tabs"])?, k)?, j)?, "id")?;
                            u.put(
                                target_obj,
                                key_at,
                                u.plus(
                                    u.at(target_obj, key_at)?,
                                    u.plus(v_final_text, u.get(this, "_nline")?),
                                ),
                            )?
                        };
                        if !u.equals(u.get(this, "_activeMode")?, k) {
                            u.set(
                                u.at(u.at(u.path(this, &["_data", "tabs"])?, k)?, j)?,
                                "updated",
                                Flag(true),
                            )?;
                            u.send(
                                u.class("ExternalInterface")?,
                                "call",
                                &[u.text("sound_play"), Number(5.0)],
                            )?;
                        } else if !u.equals(u.get(this, "_activeTab")?, j) {
                            u.set(
                                u.at(u.at(u.path(this, &["_data", "tabs"])?, k)?, j)?,
                                "updated",
                                Flag(true),
                            )?;
                            u.send(
                                u.class("ExternalInterface")?,
                                "call",
                                &[u.text("sound_play"), Number(5.0)],
                            )?;
                            u.send(this, "invalidateState", &[])?;
                        }
                        break;
                    }
                } else {
                    i = Number(0.0);

                    while u.compare(
                        i,
                        u.path(
                            u.at(u.at(u.path(this, &["_data", "tabs"])?, k)?, j)?,
                            &["channels", "length"],
                        )?,
                        Comparison::Less,
                    ) {
                        u.iteration()?;
                        if u.equals(
                            u.at(
                                u.get(
                                    u.at(u.at(u.path(this, &["_data", "tabs"])?, k)?, j)?,
                                    "channels",
                                )?,
                                i,
                            )?,
                            u.get(value, "type")?,
                        ) {
                            {
                                let target_obj = u.get(this, "_messages")?;
                                let key_at = u.get(
                                    u.at(u.at(u.path(this, &["_data", "tabs"])?, k)?, j)?,
                                    "id",
                                )?;
                                u.put(
                                    target_obj,
                                    key_at,
                                    u.plus(
                                        u.at(target_obj, key_at)?,
                                        u.plus(v_final_text, u.get(this, "_nline")?),
                                    ),
                                )?
                            };
                            if !u.equals(u.get(this, "_activeTab")?, j) {
                                u.set(
                                    u.at(u.at(u.path(this, &["_data", "tabs"])?, k)?, j)?,
                                    "updated",
                                    Flag(true),
                                )?;
                                u.send(this, "invalidateState", &[])?;
                            }
                            break;
                        }
                        i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                    }
                }
                j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
            }
            k = Number(f64::from(u.int(Number((u.number(k)) + 1.0))));
        }
        u.send(this, "findAppropriateTab", &[value, v_final_text])?;
        Ok(Undefined)
    }

    fn clear_channel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.put(u.get(this, "_messages")?, value, u.text(""))?;
        Ok(Undefined)
    }

    fn active_tab_id(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(
            u.at(
                u.at(
                    u.path(this, &["_data", "tabs"])?,
                    u.get(this, "_activeMode")?,
                )?,
                u.get(this, "_activeTab")?,
            )?,
            "id",
        )?) as u32)))
    }

    fn set_new_adress(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn srart_message(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_local_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "_data")?, "name", value)?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut i = Number(0.0);
        while u.compare(i, u.get(value, "length")?, Comparison::Less) {
            u.iteration()?;
            u.set(u.at(value, i)?, "index", u.plus(i, Number(1.0)))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(u.get(this, "_data")?, "channels_data", value)?;
        i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_data", "channels_data", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;

            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn submit_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "sendText", &[])?;
        Ok(Undefined)
    }

    fn set_focus_handler(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn update_chat_size(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn check_lenght(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_styled_text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        Ok(u.coerce(u.get(value, "text")?, Kind::String))
    }

    fn add_message(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_style_sheet(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn invalidate_chat_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        if !(u.truth(u.get(this, "layoutData")?)) {
            u.set(
                this,
                "layoutData",
                u.construct(u.class("scaleform.clik.layout.LayoutData")?, &[])?,
            )?;
        }
        let v_ts = u.construct(u.class("Object")?, &[])?;
        u.set(v_ts, "color", u.text("#999999"))?;
        let v_ts_nickname = u.construct(u.class("Object")?, &[])?;
        u.set(v_ts, "color", u.text("#d3d3d3"))?;
        let v_ts_ingame = u.construct(u.class("Object")?, &[])?;
        u.set(v_ts_ingame, "color", u.text("#F2F2F2"))?;
        let v_ts_player = u.construct(u.class("Object")?, &[])?;
        u.set(v_ts_player, "color", u.text("#f5f33e"))?;
        u.set(v_ts_player, "fontWeight", u.text("bold"))?;
        u.set(v_ts_player, "fontSize", Number(15.0))?;
        let v_ts_player_squad = u.construct(u.class("Object")?, &[])?;
        u.set(
            v_ts_player_squad,
            "color",
            u.get(u.class("survarium.constants.Colors")?, "SQUAD_ST")?,
        )?;
        u.set(v_ts_player_squad, "fontWeight", u.text("bold"))?;
        u.set(v_ts_player_squad, "fontSize", Number(15.0))?;
        let v_ts_name = u.construct(u.class("Object")?, &[])?;
        u.set(v_ts_name, "color", u.text("#d3d3d3"))?;
        u.set(v_ts_name, "fontWeight", u.text("bold"))?;
        u.set(v_ts_name, "fontSize", Number(15.0))?;
        let v_ts_name_enemy = u.construct(u.class("Object")?, &[])?;
        u.set(v_ts_name_enemy, "color", u.text("#EC5662"))?;
        u.set(v_ts_name_enemy, "fontWeight", u.text("bold"))?;
        u.set(v_ts_name_enemy, "fontSize", Number(15.0))?;
        let v_ts_time = u.construct(u.class("Object")?, &[])?;
        u.set(v_ts_time, "color", u.text("#A2A2A2"))?;
        let v_ad = u.construct(u.class("Object")?, &[])?;
        u.set(v_ad, "color", u.text("#EC5662"))?;
        u.set(v_ad, "fontStyle", u.text("italic"))?;
        let v_cl = u.construct(u.class("Object")?, &[])?;
        u.set(v_cl, "color", u.text("#079DD5"))?;
        let v_pr = u.construct(u.class("Object")?, &[])?;
        u.set(v_pr, "color", u.text("#66FF66"))?;
        let v_ns = u.construct(u.class("Object")?, &[])?;
        u.set(v_ns, "color", u.text("#FF0000"))?;
        let v_mh = u.construct(u.class("Object")?, &[])?;
        u.set(v_mh, "color", u.text("#FFC000"))?;
        let v_tm = u.construct(u.class("Object")?, &[])?;
        u.set(v_tm, "color", u.text("#079DD5"))?;
        let v_ns_h = u.construct(u.class("Object")?, &[])?;
        u.set(v_ns_h, "color", u.text("#F2F1BC"))?;
        u.set(v_ns_h, "fontWeight", u.text("bold"))?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("WhiteInGame"), v_ts_ingame],
        )?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("WhiteName"), v_ts_name],
        )?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("WhiteNameEnemy"), v_ts_name_enemy],
        )?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("WhiteTime"), v_ts_time],
        )?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("WhiteLocal"), v_ts_player],
        )?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("SquadName"), v_ts_player_squad],
        )?;
        u.send(u.get(this, "_style")?, "setStyle", &[u.text("White"), v_ts])?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("WhiteNickname"), v_ts_nickname],
        )?;
        u.send(u.get(this, "_style")?, "setStyle", &[u.text("Pink"), v_ad])?;
        u.send(u.get(this, "_style")?, "setStyle", &[u.text("Blue"), v_cl])?;
        u.send(u.get(this, "_style")?, "setStyle", &[u.text("Green"), v_pr])?;
        u.send(u.get(this, "_style")?, "setStyle", &[u.text("Red"), v_ad])?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("Yellow"), v_ts_player],
        )?;
        let v_vg = u.construct(u.class("Object")?, &[])?;
        u.set(v_vg, "color", u.text("#EC7820"))?;
        let v_gm = u.construct(u.class("Object")?, &[])?;
        u.set(v_gm, "color", u.text("#7075cc"))?;
        let v_vg_dull = u.construct(u.class("Object")?, &[])?;
        u.set(v_vg_dull, "color", u.text("#E47327"))?;
        let v_gm_dull = u.construct(u.class("Object")?, &[])?;
        u.set(v_gm_dull, "color", u.text("#7477a6"))?;
        let v_ts_player_text = u.construct(u.class("Object")?, &[])?;
        u.set(v_ts_player_text, "color", u.text("#e9e8a1"))?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("PlayerText"), v_ts_player_text],
        )?;
        u.send(u.get(this, "_style")?, "setStyle", &[u.text("GM"), v_gm])?;
        u.send(u.get(this, "_style")?, "setStyle", &[u.text("VG"), v_vg])?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("GMText"), v_gm_dull],
        )?;
        u.send(
            u.get(this, "_style")?,
            "setStyle",
            &[u.text("VGText"), v_vg_dull],
        )?;
        u.send(this, "setStyleSheet", &[])?;
        Ok(Undefined)
    }

    fn find_appropriate_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let text = u.coerce(Value::arg(args, 1), Kind::String);
        let mut i: Value;
        if !u.equals(u.get(this, "_activeTab")?, Number(-1.0)) {
            if !u.get(value, "tab_id")?.missing() {
                if u.equals(
                    u.get(
                        u.at(
                            u.at(
                                u.path(this, &["_data", "tabs"])?,
                                u.get(this, "_activeMode")?,
                            )?,
                            u.get(this, "_activeTab")?,
                        )?,
                        "id",
                    )?,
                    u.get(value, "tab_id")?,
                ) {
                    u.send(this, "addMessage", &[text])?;
                }
            } else {
                i = Number(0.0);

                while u.compare(
                    i,
                    u.path(
                        u.at(
                            u.at(
                                u.path(this, &["_data", "tabs"])?,
                                u.get(this, "_activeMode")?,
                            )?,
                            u.get(this, "_activeTab")?,
                        )?,
                        &["channels", "length"],
                    )?,
                    Comparison::Less,
                ) {
                    u.iteration()?;
                    if u.equals(
                        u.at(
                            u.get(
                                u.at(
                                    u.at(
                                        u.path(this, &["_data", "tabs"])?,
                                        u.get(this, "_activeMode")?,
                                    )?,
                                    u.get(this, "_activeTab")?,
                                )?,
                                "channels",
                            )?,
                            i,
                        )?,
                        u.get(value, "type")?,
                    ) {
                        u.send(this, "addMessage", &[text])?;
                        break;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
            }
        }
        Ok(Undefined)
    }

    fn size(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn go_fake_message(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(true))
    }

    fn send_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let v_received: Value;
        let slected = Number(f64::from(u.int(u.get(
            u.at(
                u.at(
                    u.path(this, &["_data", "tabs"])?,
                    u.get(this, "_activeMode")?,
                )?,
                u.get(this, "_activeTab")?,
            )?,
            "channel_to_send",
        )?)));
        if u.is(u.get(this, "send_function")?, u.class("Function")?) {
            v_received = u.send(
                this,
                "send_function",
                &[u.get(this, "text_inpput")?, slected],
            )?;
            return Ok(Flag(u.truth(v_received)));
        }
        Ok(Flag(false))
    }

    fn linked(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let sub_name = u.coerce(Value::arg(args, 1), Kind::String);
        Ok(u.coerce(
            u.add(&[
                u.text("<a href='event:"),
                sub_name,
                u.text(":"),
                value,
                u.text("'>"),
                value,
                u.text("</a>"),
            ]),
            Kind::String,
        ))
    }

    fn clear_tabs(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i: Value;
        if u.truth(u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?) {
            i = Number(0.0);

            while u.compare(
                i,
                u.get(
                    u.at(
                        u.path(this, &["_data", "tabs"])?,
                        u.get(this, "_activeMode")?,
                    )?,
                    "length",
                )?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if !(u.truth(u.get(
                    u.at(
                        u.at(
                            u.path(this, &["_data", "tabs"])?,
                            u.get(this, "_activeMode")?,
                        )?,
                        i,
                    )?,
                    "bool_save_history",
                )?)) {
                    u.send(
                        this,
                        "clearChannel",
                        &[u.get(
                            u.at(
                                u.at(
                                    u.path(this, &["_data", "tabs"])?,
                                    u.get(this, "_activeMode")?,
                                )?,
                                i,
                            )?,
                            "id",
                        )?],
                    )?;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        Ok(Undefined)
    }

    fn styled_char(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let style = u.coerce(Value::arg(args, 1), Kind::String);
        Ok(u.coerce(
            u.add(&[
                u.text("<"),
                style,
                u.text(">"),
                u.send(u.class("survarium.Util")?, "escapeHtml", &[value])?,
                u.text("</"),
                style,
                u.text(">"),
            ]),
            Kind::String,
        ))
    }

    fn styled(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let style = u.coerce(Value::arg(args, 1), Kind::String);
        Ok(u.coerce(
            u.add(&[
                u.text("<"),
                style,
                u.text(">"),
                value,
                u.text("</"),
                style,
                u.text(">"),
            ]),
            Kind::String,
        ))
    }

    fn get_color(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        let mut i: Value;
        if (u.truth(u.get(this, "_data")?)) && (u.truth(u.path(this, &["_data", "channels_data"])?))
        {
            i = Number(0.0);

            while u.compare(
                i,
                u.path(this, &["_data", "channels_data", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.path(this, &["_data", "channels_data"])?, i)?, "id")?,
                    value,
                ) {
                    return Ok(u.coerce(
                        u.get(
                            u.at(u.path(this, &["_data", "channels_data"])?, i)?,
                            "color",
                        )?,
                        Kind::String,
                    ));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        Ok(u.text(""))
    }

    fn check_input_key_for_submit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(u.get(event, "keyCode")?, Number(150.0)) {
            u.send(this, "submitText", &[])?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "TIME", u.text("WhiteTime"))?;
        u.set(this, "PLAYER", u.text("WhiteLocal"))?;
        u.set(this, "PLAYER_TEXT", u.text("PlayerText"))?;
        u.set(this, "NICKNAME", u.text("WhiteName"))?;
        u.set(this, "NICKNAME_SQUAD", u.text("SquadName"))?;
        u.set(
            this,
            "PRIVATE_CHANNELS",
            u.list(&[Number(4.0), Number(1.0), Number(3.0)]),
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_messages", u.list(&[]))?;
        u.set(this, "_channels", u.list(&[]))?;
        u.set(this, "_style", u.construct(u.class("StyleSheet")?, &[])?)?;
        u.set(this, "_data", u.construct(u.class("Object")?, &[])?)?;
        u.set(this, "_given", u.list(&[]))?;
        u.set(this, "_nline", u.text("\x0a"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        if !(u.truth(u.path(this, &["_data", "tabs"])?)) {
            u.set(
                u.get(this, "_data")?,
                "tabs",
                u.construct(u.class("Array")?, &[])?,
            )?;
        }
        Ok(Undefined)
    }
}

pub mod game_chat {
    use super::*;
    pub const GAME_CHAT: Panel = Panel {
        name: "survarium.chat.GameChat",
        base: "survarium.chat.Chat",
        interfaces: &[],
        shared: &[Field("NICKNAME_ENEMY", Kind::String)],
        instance: &[
            Field("messageContainer", Kind::Reference),
            Field("textFieldName", Kind::Reference),
            Field("_teamChannel", Kind::Boolean),
            Write("width", set_width),
            Write("height", set_height),
            Write("teamChannel", set_team_channel),
            Method("offers", offers),
            Method("focusTab", focus_tab),
            Method("set_focus_handler", set_focus_handler),
            Method("startEnterMessage", start_enter_message),
            Method("stopEnterMessage", stop_enter_message),
            Method("nextTab", next_tab),
            Method("clear", clear),
            Method("prevTab", prev_tab),
            Method("setNewAdress", set_new_adress),
            Method("srartMessage", srart_message),
            Method("submitText", submit_text),
            Method("onNewState", on_new_state),
            Method("updateChatData", update_chat_data),
            Method("stop_enter_text", stop_enter_text),
            Method("start_enter_text", start_enter_text),
            Method("onCC", on_cc),
            Method("moveCaret", move_caret),
            Method("setStyleSheet", set_style_sheet),
            Method("addMessage", add_message),
            Method("introductionReady", introduction_ready),
            Method("addIntroduction", add_introduction),
            Method("addRoomLine", add_room_line),
            Method("onLocal", on_local),
            Method("get_styled_text", get_styled_text),
            Method("configUI", config_ui),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(
            u.get(this, "text_inpput")?,
            "setSize",
            &[
                Number(
                    ((u.number(value)) - (140.0))
                        - (u.number(u.path(this, &["text_inpput", "x"])?)),
                ),
                u.path(this, &["text_inpput", "height"])?,
            ],
        )?;
        u.base_set(this, "survarium.chat.Chat", "width", value)?;
        Ok(Undefined)
    }

    fn set_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.set(
            u.get(this, "text_inpput")?,
            "y",
            Number((u.number(value)) - (476.0)),
        )?;
        u.base_set(this, "survarium.chat.Chat", "height", value)?;
        Ok(Undefined)
    }

    fn set_team_channel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(u.get(this, "_teamChannel")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_teamChannel", value)?;
        u.send(this, "offerTabs", &[])?;
        u.send(this, "updateChatData", &[])?;
        Ok(Undefined)
    }

    fn offers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab = Value::arg(args, 0);
        Ok(Flag(u.truth({
            let test = u.get(this, "_teamChannel")?;
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(!u.equals(u.get(tab, "channel_to_send")?, Number(6.0)));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.equals(u.get(tab, "channel_to_send")?, Number(7.0)))
                    }
                }
            }
        })))
    }

    fn focus_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.base_send(this, "survarium.chat.Chat", "focusTab", &[id])?;
        u.send(this, "updateChatData", &[])?;
        Ok(Undefined)
    }

    fn set_focus_handler(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let bool = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(bool) {
            u.send(
                u.path(this, &["text_inpput", "textField"])?,
                "addEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                    u.get(this, "start_enter_text")?,
                ],
            )?;
        } else {
            u.send(
                u.path(this, &["text_inpput", "textField"])?,
                "removeEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                    u.get(this, "start_enter_text")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn start_enter_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.truth(u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?)) && (u.truth(u.at(
            u.at(
                u.path(this, &["_data", "tabs"])?,
                u.get(this, "_activeMode")?,
            )?,
            u.get(this, "_activeTab")?,
        )?)) {
            u.set(
                u.get(this, "textFieldName")?,
                "text",
                u.plus(
                    u.get(
                        u.at(
                            u.at(
                                u.path(this, &["_data", "tabs"])?,
                                u.get(this, "_activeMode")?,
                            )?,
                            u.get(this, "_activeTab")?,
                        )?,
                        "name",
                    )?,
                    u.text(":"),
                ),
            )?;
        }
        u.set(u.get(this, "textFieldName")?, "visible", Flag(true))?;
        u.set(
            u.get(this, "text_inpput")?,
            "x",
            Number((u.number(u.path(this, &["textFieldName", "width"])?)) - (2.0)),
        )?;
        u.set(u.get(this, "text_inpput")?, "visible", Flag(true))?;
        u.set(
            u.get(this, "stage")?,
            "focus",
            u.path(this, &["text_inpput", "textField"])?,
        )?;
        Ok(Undefined)
    }

    fn stop_enter_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "textFieldName")?, "visible", Flag(true))?;
        u.set(u.get(this, "textFieldName")?, "visible", Flag(false))?;
        u.set(u.get(this, "stage")?, "focus", Null)?;
        u.set(u.get(this, "text_inpput")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn next_tab(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_activeTab",
            Number((u.number(u.get(this, "_activeTab")?)) + 1.0),
        )?;
        if u.equals(
            u.get(this, "_activeTab")?,
            u.get(
                u.at(
                    u.path(this, &["_data", "tabs"])?,
                    u.get(this, "_activeMode")?,
                )?,
                "length",
            )?,
        ) {
            u.set(this, "_activeTab", Number(0.0))?;
        }
        if u.truth(u.get(this, "textFieldName")?) {
            u.set(
                u.get(this, "textFieldName")?,
                "text",
                u.plus(
                    u.get(
                        u.at(
                            u.at(
                                u.path(this, &["_data", "tabs"])?,
                                u.get(this, "_activeMode")?,
                            )?,
                            u.get(this, "_activeTab")?,
                        )?,
                        "name",
                    )?,
                    u.text(":"),
                ),
            )?;
            u.set(
                u.get(this, "text_inpput")?,
                "x",
                Number((u.number(u.path(this, &["textFieldName", "width"])?)) - (2.0)),
            )?;
        }
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "messageContainer")?, "clear", &[Flag(true)])?;
        u.set(this, "_data", u.construct(u.class("Object")?, &[])?)?;
        u.set(u.get(this, "_data")?, "tabs", u.list(&[]))?;
        u.set(this, "_given", u.list(&[]))?;
        u.set(this, "_activeTab", Number(0.0))?;
        u.set(this, "_messages", u.list(&[]))?;
        u.set(this, "_channels", u.list(&[]))?;
        u.set(this, "_activeMode", Number(0.0))?;
        Ok(Undefined)
    }

    fn prev_tab(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_activeTab",
            Number((u.number(u.get(this, "_activeTab")?)) - 1.0),
        )?;
        if u.equals(u.get(this, "_activeTab")?, Number(-1.0)) {
            u.set(
                this,
                "_activeTab",
                Number(
                    (u.number(u.get(
                        u.at(
                            u.path(this, &["_data", "tabs"])?,
                            u.get(this, "_activeMode")?,
                        )?,
                        "length",
                    )?)) - (1.0),
                ),
            )?;
        }
        if u.truth(u.get(this, "textFieldName")?) {
            u.set(
                u.get(this, "textFieldName")?,
                "text",
                u.plus(
                    u.get(
                        u.at(
                            u.at(
                                u.path(this, &["_data", "tabs"])?,
                                u.get(this, "_activeMode")?,
                            )?,
                            u.get(this, "_activeTab")?,
                        )?,
                        "name",
                    )?,
                    u.text(":"),
                ),
            )?;
            u.set(
                u.get(this, "text_inpput")?,
                "x",
                Number((u.number(u.path(this, &["textFieldName", "width"])?)) - (2.0)),
            )?;
        }
        Ok(Undefined)
    }

    fn set_new_adress(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);

        _ = u.coerce(u.path(this, &["text_inpput", "text"])?, Kind::String);
        u.set(u.get(this, "text_inpput")?, "text", value)?;
        u.send(
            u.get(this, "text_inpput")?,
            "addEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "onCC")?],
        )?;
        Ok(Undefined)
    }

    fn srart_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "text_inpput")?, "text", value)?;
        u.send(
            u.get(this, "text_inpput")?,
            "addEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "onCC")?],
        )?;
        Ok(Undefined)
    }

    fn submit_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.path(this, &["text_inpput", "text"])?, u.text("")) {
            return Ok(Undefined);
        }
        _ = u.coerce(u.path(this, &["text_inpput", "text"])?, Kind::String);
        let is_valid = Flag(u.truth(u.send(this, "sendText", &[])?));
        if u.truth(is_valid) {
            u.set(u.get(this, "text_inpput")?, "text", u.text(""))?;
            u.set(
                u.path(this, &["text_inpput", "textField"])?,
                "text",
                u.text(""),
            )?;
        }
        Ok(Undefined)
    }

    fn on_new_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "text_inpput")?,
            "removeEventListener",
            &[u.text("stateChange"), u.get(this, "onNewState")?],
        )?;
        u.send(this, "moveCaret", &[])?;
        Ok(Undefined)
    }

    fn update_chat_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let slected: Value = if (u.truth(u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?)) && (u.truth(u.at(
            u.at(
                u.path(this, &["_data", "tabs"])?,
                u.get(this, "_activeMode")?,
            )?,
            u.get(this, "_activeTab")?,
        )?)) {
            Number(f64::from(u.int(u.get(
                u.at(
                    u.at(
                        u.path(this, &["_data", "tabs"])?,
                        u.get(this, "_activeMode")?,
                    )?,
                    u.get(this, "_activeTab")?,
                )?,
                "id",
            )?)))
        } else {
            return Ok(Undefined);
        };
        if u.truth(u.get(this, "messageContainer")?) {
            u.send(u.get(this, "messageContainer")?, "clear", &[])?;
            if u.truth(u.at(u.get(this, "_messages")?, slected)?) {
                u.send(
                    u.get(this, "messageContainer")?,
                    "addText",
                    &[u.at(u.get(this, "_messages")?, slected)?],
                )?;
            }
        }
        if u.truth(u.get(this, "textFieldName")?) {
            u.set(
                u.get(this, "textFieldName")?,
                "text",
                u.plus(
                    u.get(
                        u.at(
                            u.at(
                                u.path(this, &["_data", "tabs"])?,
                                u.get(this, "_activeMode")?,
                            )?,
                            u.get(this, "_activeTab")?,
                        )?,
                        "name",
                    )?,
                    u.text(":"),
                ),
            )?;
            u.set(
                u.get(this, "text_inpput")?,
                "x",
                Number((u.number(u.path(this, &["textFieldName", "width"])?)) - (2.0)),
            )?;
        }
        Ok(Undefined)
    }

    fn stop_enter_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = args.first().copied().unwrap_or(Null);
        if (((!u.get(e, "relatedObject")?.missing())
            && (!u.equals(u.get(e, "relatedObject")?, u.get(this, "text_inpput")?)))
            && (!(u.truth(u.get(this, "ignoreFocus")?))))
            || ((u.truth(u.get(this, "_isTyping")?)) && (!(u.truth(u.get(this, "ignoreFocus")?))))
        {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("chat_enter_cancel")],
            )?;
            u.set(this, "_isTyping", Flag(false))?;
        }
        u.set(this, "ignoreFocus", Flag(false))?;
        u.send(u.get(this, "messageContainer")?, "resumeHideout", &[])?;
        Ok(Undefined)
    }

    fn start_enter_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = args.first().copied().unwrap_or(Null);

        if (!u.get(e, "relatedObject")?.missing()) && (!(u.truth(u.get(this, "ignoreFocus")?))) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("chat_enter_start")],
            )?;
        }
        u.set(this, "ignoreFocus", Flag(false))?;
        u.set(this, "_isTyping", Flag(true))?;
        u.send(
            u.get(this, "text_inpput")?,
            "addEventListener",
            &[u.text("stateChange"), u.get(this, "onNewState")?],
        )?;
        if (u.truth(u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?)) && (u.truth(u.at(
            u.at(
                u.path(this, &["_data", "tabs"])?,
                u.get(this, "_activeMode")?,
            )?,
            u.get(this, "_activeTab")?,
        )?)) {
            _ = Number(f64::from(u.int(u.get(
                u.at(
                    u.at(
                        u.path(this, &["_data", "tabs"])?,
                        u.get(this, "_activeMode")?,
                    )?,
                    u.get(this, "_activeTab")?,
                )?,
                "id",
            )?)));
        } else {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "messageContainer")?) {
            u.send(u.get(this, "messageContainer")?, "showLastMessages", &[])?;
            u.send(u.get(this, "messageContainer")?, "stopHideout", &[])?;
        }
        Ok(Undefined)
    }

    fn on_cc(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "moveCaret", &[])?;
        u.send(
            u.get(this, "text_inpput")?,
            "removeEventListener",
            &[u.get(u.class("Event")?, "RENDER")?, u.get(this, "onCC")?],
        )?;
        Ok(Undefined)
    }

    fn move_caret(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "setSelection",
            &[
                u.path(this, &["text_inpput", "textField", "text", "length"])?,
                u.path(this, &["text_inpput", "textField", "text", "length"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn set_style_sheet(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "messageContainer")?,
            "styleSheet",
            u.get(this, "_style")?,
        )?;
        Ok(Undefined)
    }

    fn add_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(
            u.get(this, "messageContainer")?,
            "addMessage",
            &[u.plus(value, u.get(this, "_nline")?)],
        )?;
        Ok(Undefined)
    }

    fn introduction_ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = {
                let test = {
                    let test = Flag(!u.get(this, "messageContainer")?.missing());
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(!u.get(this, "send_function")?.missing())
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    u.at(
                        u.path(this, &["_data", "tabs"])?,
                        u.get(this, "_activeMode")?,
                    )?
                }
            };
            if !u.truth(test) {
                test
            } else {
                Flag(u.compare(
                    u.get(
                        u.at(
                            u.path(this, &["_data", "tabs"])?,
                            u.get(this, "_activeMode")?,
                        )?,
                        "length",
                    )?,
                    Number(0.0),
                    Comparison::Greater,
                ))
            }
        })))
    }

    fn add_introduction(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let text = u.coerce(Value::arg(args, 0), Kind::String);

        let mut tab: Value;
        if !(u.truth(u.get(this, "_isTyping")?)) {
            u.set(u.get(this, "text_inpput")?, "visible", Flag(false))?;
            u.set(u.get(this, "textFieldName")?, "visible", Flag(false))?;
        }
        let escaped = u.coerce(
            u.send(u.class("survarium.Util")?, "escapeHtml", &[text])?,
            Kind::String,
        );
        let line = u.coerce(
            u.add(&[
                u.text("<font size='15' color='#F2F2F2'><b>System:</b> "),
                escaped,
                u.text("</font>"),
            ]),
            Kind::String,
        );
        {
            let iteration_values = u.at(
                u.path(this, &["_data", "tabs"])?,
                u.get(this, "_activeMode")?,
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tab = u.at(iteration_values, key_of)?;
                {
                    let target_obj = u.get(this, "_messages")?;
                    let key_at = u.get(tab, "id")?;
                    u.put(
                        target_obj,
                        key_at,
                        u.plus(
                            u.at(target_obj, key_at)?,
                            u.plus(line, u.get(this, "_nline")?),
                        ),
                    )?
                };
            }
        }
        u.send(
            u.get(this, "messageContainer")?,
            "addText",
            &[u.plus(line, u.get(this, "_nline")?)],
        )?;
        Ok(Undefined)
    }

    fn add_room_line(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut tab: Value;
        if !(u.truth(u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?)) {
            return Ok(Undefined);
        }
        u.set(value, "color", u.text("White"))?;
        let line = u.coerce(u.send(this, "get_styled_text", &[value])?, Kind::String);
        {
            let iteration_values = u.at(
                u.path(this, &["_data", "tabs"])?,
                u.get(this, "_activeMode")?,
            )?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tab = u.at(iteration_values, key_of)?;
                {
                    let target_obj = u.get(this, "_messages")?;
                    let key_at = u.get(tab, "id")?;
                    u.put(
                        target_obj,
                        key_at,
                        u.plus(
                            u.at(target_obj, key_at)?,
                            u.plus(line, u.get(this, "_nline")?),
                        ),
                    )?
                };
            }
        }
        u.send(this, "addMessage", &[line])?;
        Ok(Undefined)
    }

    fn on_local(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "text_inpput")?, "defaultText", value)?;
        Ok(Undefined)
    }

    fn get_styled_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let style: Value;
        let is_squad: Value;
        let is_ally: Value;
        let slyle_str = u.coerce(
            u.string(if !u.get(value, "color")?.missing() {
                u.get(value, "color")?
            } else {
                u.send(this, "getColor", &[u.get(value, "type")?])?
            }),
            Kind::String,
        );
        if !(u.truth(u.get(value, "name")?)) {
            return Ok(u.coerce(
                u.send(this, "styledChar", &[u.get(value, "text")?, slyle_str])?,
                Kind::String,
            ));
        }
        if u.equals(u.path(this, &["_data", "name"])?, u.get(value, "name")?) {
            style = u.coerce(
                u.get(u.class("survarium.chat.Chat")?, "PLAYER")?,
                Kind::String,
            );
        } else {
            is_squad = Flag(u.equals(slyle_str, u.text("Green")));
            if u.truth(is_squad) {
                style = u.coerce(
                    u.get(u.class("survarium.chat.Chat")?, "NICKNAME_SQUAD")?,
                    Kind::String,
                );
            } else {
                is_ally = Flag(!u.equals(slyle_str, u.text("Red")));
                style = u.coerce(
                    if u.truth(is_ally) {
                        u.get(u.class("survarium.chat.Chat")?, "NICKNAME")?
                    } else {
                        u.get(u.class("survarium.chat.GameChat")?, "NICKNAME_ENEMY")?
                    },
                    Kind::String,
                );
            }
        }
        Ok(u.coerce(
            u.add(&[
                u.send(
                    this,
                    "styledChar",
                    &[u.plus(u.get(value, "name")?, u.text(":")), style],
                )?,
                u.text(" "),
                u.send(
                    this,
                    "styledChar",
                    &[u.get(value, "text")?, u.text("WhiteInGame")],
                )?,
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.chat.Chat", "configUI", &[])?;
        u.send(
            u.get(this, "text_inpput")?,
            "addEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_UP")?,
                u.get(this, "checkInputKeyForSubmit")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "stop_enter_text")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "start_enter_text")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "NICKNAME_ENEMY", u.text("WhiteNameEnemy"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_teamChannel", Flag(true))?;
        u.base_init(this, "survarium.chat.Chat", &[])?;
        Ok(Undefined)
    }
}

pub mod message_log_list {
    use super::*;
    pub const MESSAGE_LOG_LIST: Panel = Panel {
        name: "survarium.chat.MessageLogList",
        base: "MovieClip",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("_fastHideTime", Kind::Int),
            Field("_longHideTime", Kind::Int),
            Field("_isHiding", Kind::Boolean),
            Field("_messages", Kind::Reference),
            Field("_renderers", Kind::Reference),
            Field("_targets", Kind::Reference),
            Field("_style", Kind::Reference),
            Field("_move_tween", Kind::Reference),
            Field("_item_tweens", Kind::Reference),
            Field("_move", Kind::Number),
            Field("_height", Kind::Int),
            Field("_hideTimer", Kind::Reference),
            Field("_nextHideTime", Kind::Int),
            Read("numMessages", get_num_messages),
            Write("styleSheet", set_style_sheet),
            Method("setText", set_text),
            Method("addText", add_text),
            Method("addMessage", add_message),
            Method("startTimer", start_timer),
            Method("onTimerEvent", on_timer_event),
            Method("reset", reset),
            Method("showLastMessages", show_last_messages),
            Method("clear", clear),
            Method("stopHideout", stop_hideout),
            Method("resumeHideout", resume_hideout),
            Method("toString", to_string),
            Write("move", set_move),
            Read("move", get_move),
            Method("clearTimer", clear_timer),
            Method("hideItem", hide_item),
            Method("items_height", items_height),
            Method("messages_height", messages_height),
            Method("validateRenderers", validate_renderers),
        ],
        start: None,
        create: Some(build),
    };

    fn get_num_messages(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?),
        )))
    }

    fn set_style_sheet(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_style", value)?;
        Ok(Undefined)
    }

    fn set_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = u.coerce(Value::arg(args, 0), Kind::String);

        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(this, "removeChild", &[u.at(u.get(this, "_renderers")?, i)?])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        let item_renderer: Value = if !(u.truth(u.path(this, &["_renderers", "length"])?)) {
            u.construct(u.class("MessageRenderer")?, &[])?
        } else {
            u.at(u.get(this, "_renderers")?, Number(0.0))?
        };
        u.set(u.get(this, "_renderers")?, "length", Number(0.0))?;
        u.set(u.get(this, "_targets")?, "length", Number(0.0))?;
        u.set(
            u.path(item_renderer, &["textContainer", "textField"])?,
            "styleSheet",
            u.get(this, "_style")?,
        )?;
        u.set(item_renderer, "y", Number(0.0))?;
        let v_start_index = u.send(value, "split", &[u.text("\x0a")])?;

        while u.compare(
            u.get(v_start_index, "length")?,
            Number(10.0),
            Comparison::Greater,
        ) {
            u.iteration()?;
            u.send(v_start_index, "shift", &[])?;
        }
        value = u.coerce(
            u.send(v_start_index, "join", &[u.text("\x0a")])?,
            Kind::String,
        );
        u.set(u.get(item_renderer, "textField")?, "htmlText", value)?;
        u.send(this, "addChild", &[item_renderer])?;
        u.put(
            u.get(this, "_targets")?,
            u.path(this, &["_renderers", "length"])?,
            u.get(item_renderer, "y")?,
        )?;
        u.send(u.get(this, "_renderers")?, "push", &[item_renderer])?;
        u.send(this, "clearTimer", &[])?;
        u.send(this, "validateRenderers", &[])?;
        Ok(Undefined)
    }

    fn add_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(this, "addMessage", &[value, Flag(true)])?;
        Ok(Undefined)
    }

    fn add_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = u.coerce(Value::arg(args, 0), Kind::String);
        let use_alpha = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));

        let v_start_index: Value;
        let item_renderer = u.construct(u.class("MessageRenderer")?, &[])?;
        u.set(
            u.path(item_renderer, &["textContainer", "textField"])?,
            "styleSheet",
            u.get(this, "_style")?,
        )?;
        if !(u.truth(use_alpha)) {
            u.set(u.get(item_renderer, "textContainer")?, "alpha", Number(0.0))?;
            u.set(
                u.path(item_renderer, &["textContainer", "textField"])?,
                "htmlText",
                value,
            )?;
        } else {
            v_start_index = u.send(value, "split", &[u.text("\x0a")])?;

            while u.compare(
                u.get(v_start_index, "length")?,
                Number(10.0),
                Comparison::Greater,
            ) {
                u.iteration()?;
                u.send(v_start_index, "shift", &[])?;
            }
            value = u.coerce(
                u.send(v_start_index, "join", &[u.text("\x0a")])?,
                Kind::String,
            );
            u.set(
                u.path(item_renderer, &["textContainer", "textField"])?,
                "htmlText",
                value,
            )?;
        }
        u.set(item_renderer, "y", u.send(this, "items_height", &[])?)?;
        u.send(this, "addChild", &[item_renderer])?;
        let i = Number(f64::from(
            u.int(u.path(this, &["_renderers", "length"])?) as u32
        ));
        u.put(u.get(this, "_targets")?, i, u.get(item_renderer, "y")?)?;
        if !(u.truth(use_alpha)) {
            u.construct(
                u.class("scaleform.clik.motion.Tween")?,
                &[
                    Number(500.0),
                    u.get(item_renderer, "textContainer")?,
                    u.record(&[("alpha", Number(1.0))]),
                    u.record(&[(
                        "ease",
                        u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
                    )]),
                ],
            )?;
        }
        u.send(u.get(this, "_renderers")?, "push", &[item_renderer])?;
        u.send(u.get(this, "_messages")?, "push", &[item_renderer])?;
        u.send(this, "clearTimer", &[])?;
        u.send(this, "validateRenderers", &[])?;
        u.send(this, "startTimer", &[u.get(this, "_longHideTime")?])?;
        Ok(Undefined)
    }

    fn start_timer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.send(u.get(this, "_hideTimer")?, "reset", &[])?;
        if u.truth(u.get(this, "_isHiding")?) {
            u.send(u.get(this, "_hideTimer")?, "start", &[])?;
        }
        u.set(
            this,
            "_nextHideTime",
            u.plus(u.builtin(Builtin::Time, &[])?, value),
        )?;
        Ok(Undefined)
    }

    fn on_timer_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        if u.compare(
            u.builtin(Builtin::Time, &[])?,
            u.get(this, "_nextHideTime")?,
            Comparison::GreaterEqual,
        ) {
            u.send(this, "hideItem", &[e])?;
        }
        Ok(Undefined)
    }

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        u.send(u.get(this, "_move_tween")?, "reset", &[])?;
        u.set(u.get(this, "_move_tween")?, "paused", Flag(true))?;
        let mut hh = Number(0.0);
        u.set(u.get(this, "_renderers")?, "length", Number(0.0))?;
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_messages", "length"])?, Comparison::Less) {
            u.iteration()?;
            renderer = u.construct(u.class("MessageRenderer")?, &[])?;
            u.set(
                u.path(renderer, &["textContainer", "textField"])?,
                "styleSheet",
                u.get(this, "_style")?,
            )?;
            u.set(
                u.path(renderer, &["textContainer", "textField"])?,
                "htmlText",
                u.path(
                    u.at(u.get(this, "_messages")?, i)?,
                    &["textContainer", "textField", "htmlText"],
                )?,
            )?;
            if u.truth(u.get(u.at(u.get(this, "_messages")?, i)?, "parent")?) {
                u.send(this, "removeChild", &[u.at(u.get(this, "_messages")?, i)?])?;
            }
            u.send(this, "addChild", &[renderer])?;
            u.set(renderer, "y", hh)?;
            u.set(renderer, "alpha", Number(1.0))?;
            u.put(u.get(this, "_targets")?, i, u.get(renderer, "y")?)?;
            u.send(u.get(this, "_renderers")?, "push", &[renderer])?;
            u.put(u.get(this, "_messages")?, i, renderer)?;
            hh = Number(f64::from(u.int(u.plus(
                hh,
                Number(f64::from(
                    u.int(u.path(renderer, &["textContainer", "textField", "textHeight"])?) as u32,
                )),
            )) as u32));
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.send(this, "startTimer", &[u.get(this, "_longHideTime")?])?;
        Ok(Undefined)
    }

    fn show_last_messages(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.equals(
            u.path(this, &["_messages", "length"])?,
            u.path(this, &["_renderers", "length"])?,
        )) || ((u.truth(u.at(u.get(this, "_renderers")?, Number(0.0))?))
            && (u.truth(u.get(u.at(u.get(this, "_renderers")?, Number(0.0))?, "fake")?)))
        {
            return Ok(Undefined);
        }
        u.send(u.get(this, "_move_tween")?, "reset", &[])?;
        u.set(u.get(this, "_move_tween")?, "paused", Flag(true))?;
        let renderer = u.construct(u.class("MessageRenderer")?, &[])?;
        u.set(
            u.path(renderer, &["textContainer", "textField"])?,
            "styleSheet",
            u.get(this, "_style")?,
        )?;
        u.set(renderer, "fake", Flag(true))?;
        let mut v_str = u.text("");
        let mut i = Number(0.0);
        while u.compare(
            i,
            Number(
                (u.number(u.path(this, &["_messages", "length"])?))
                    - (u.number(u.path(this, &["_renderers", "length"])?)),
            ),
            Comparison::Less,
        ) {
            u.iteration()?;
            v_str = u.coerce(
                u.plus(
                    v_str,
                    u.path(
                        u.at(u.get(this, "_messages")?, i)?,
                        &["textContainer", "textField", "htmlText"],
                    )?,
                ),
                Kind::String,
            );
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(
            u.path(renderer, &["textContainer", "textField"])?,
            "htmlText",
            v_str,
        )?;
        let hh = Number(f64::from(
            u.int(u.path(renderer, &["textContainer", "textField", "textHeight"])?) as u32,
        ));
        i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            {
                let target_obj = u.get(this, "_targets")?;
                let key_at = i;
                u.put(target_obj, key_at, u.plus(u.at(target_obj, key_at)?, hh))?
            };
            u.set(
                u.at(u.get(this, "_renderers")?, i)?,
                "y",
                u.at(u.get(this, "_targets")?, i)?,
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(renderer, "y", Number(0.0))?;
        u.send(this, "addChild", &[renderer])?;
        u.send(u.get(this, "_targets")?, "unshift", &[Number(0.0)])?;
        u.send(u.get(this, "_renderers")?, "unshift", &[renderer])?;
        u.send(this, "startTimer", &[u.get(this, "_longHideTime")?])?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let full = Flag(u.truth(args.first().copied().unwrap_or(Flag(false))));

        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(this, "removeChild", &[u.at(u.get(this, "_renderers")?, i)?])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(u.get(this, "_renderers")?, "length", Number(0.0))?;
        u.set(u.get(this, "_targets")?, "length", Number(0.0))?;
        if u.truth(full) {
            u.set(u.get(this, "_messages")?, "length", Number(0.0))?;
        }
        Ok(Undefined)
    }

    fn stop_hideout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_isHiding", Flag(false))?;
        u.send(u.get(this, "_hideTimer")?, "stop", &[])?;
        Ok(Undefined)
    }

    fn resume_hideout(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_isHiding", Flag(true))?;
        u.send(this, "startTimer", &[u.get(this, "_longHideTime")?])?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[MessageLogList "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn set_move(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));

        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.set(
                u.at(u.get(this, "_renderers")?, i)?,
                "y",
                u.plus(u.at(u.get(this, "_targets")?, i)?, value),
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(this, "_move", value)?;
        Ok(Undefined)
    }

    fn get_move(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_move")?)))
    }

    fn clear_timer(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(u.get(this, "_hideTimer")?, "stop", &[])?;
        Ok(Undefined)
    }

    fn hide_item(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let _ = args.first().copied().unwrap_or(Null);

        let mut i = Number(0.0);
        let renderer = u.at(u.get(this, "_renderers")?, i)?;
        if (!(u.truth(renderer))) || (!(u.truth(u.get(renderer, "parent")?))) {
            return Ok(Undefined);
        }
        if u.compare(
            u.path(this, &["_renderers", "length"])?,
            Number(1.0),
            Comparison::Greater,
        ) {
            u.send(this, "startTimer", &[u.get(this, "_fastHideTime")?])?;
        } else {
            u.send(this, "clearTimer", &[])?;
        }
        let hh = Number(f64::from(u.int(Number(f64::from(u.int(u.path(
            u.at(u.get(this, "_renderers")?, i)?,
            &["textContainer", "textField", "textHeight"],
        )?) as u32)))));
        u.construct(
            u.class("scaleform.clik.motion.Tween")?,
            &[
                Number(500.0),
                u.at(u.get(this, "_renderers")?, i)?,
                u.record(&[
                    (
                        "y",
                        u.put(
                            u.get(this, "_targets")?,
                            i,
                            Number((u.number(u.at(u.get(this, "_targets")?, i)?)) - (10.0)),
                        )?,
                    ),
                    ("alpha", Number(0.0)),
                ]),
                u.record(&[
                    (
                        "ease",
                        u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
                    ),
                    (
                        "onComplete",
                        u.get(u.at(u.get(this, "_renderers")?, i)?, "clear")?,
                    ),
                ]),
            ],
        )?;
        u.send(u.get(this, "_renderers")?, "splice", &[i, Number(1.0)])?;
        u.send(u.get(this, "_targets")?, "splice", &[i, Number(1.0)])?;
        i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            {
                let target_obj = u.get(this, "_targets")?;
                let key_at = i;
                u.put(
                    target_obj,
                    key_at,
                    Number((u.number(u.at(target_obj, key_at)?)) - (u.number(hh))),
                )?
            };
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(this, "_move", u.plus(u.get(this, "_move")?, hh))?;
        u.send(u.get(this, "_move_tween")?, "reset", &[])?;
        u.set(u.get(this, "_move_tween")?, "paused", Flag(true))?;
        u.set(
            this,
            "_move_tween",
            u.construct(
                u.class("scaleform.clik.motion.Tween")?,
                &[
                    Number(500.0),
                    this,
                    u.record(&[("move", Number(0.0))]),
                    u.record(&[(
                        "ease",
                        u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
                    )]),
                ],
            )?,
        )?;
        Ok(Undefined)
    }

    fn items_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut hn = Number(0.0);
        let mut i = Number(0.0);
        while u.compare(
            i,
            u.path(this, &["_renderers", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_renderers")?, i)?;
            if u.truth(u.get(renderer, "parent")?) {
                hn = Number(f64::from(u.int(u.plus(
                    hn,
                    Number(f64::from(
                        u.int(u.path(renderer, &["textContainer", "textField", "textHeight"])?)
                            as u32,
                    )),
                )) as u32));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Number(f64::from(u.int(hn) as u32)))
    }

    fn messages_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut renderer: Value;
        let mut hn = Number(0.0);
        let mut i = Number(0.0);
        while u.compare(i, u.path(this, &["_messages", "length"])?, Comparison::Less) {
            u.iteration()?;
            renderer = u.at(u.get(this, "_messages")?, i)?;
            hn = Number(f64::from(u.int(u.plus(
                hn,
                Number(f64::from(
                    u.int(u.path(renderer, &["textContainer", "textField", "textHeight"])?) as u32,
                )),
            )) as u32));
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Number(f64::from(u.int(hn) as u32)))
    }

    fn validate_renderers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        while u.compare(
            u.get(this, "_height")?,
            u.send(this, "messages_height", &[])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(
                u.get(this, "_messages")?,
                "splice",
                &[Number(0.0), Number(1.0)],
            )?;
        }

        while u.compare(
            u.get(this, "_height")?,
            u.send(this, "items_height", &[])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            u.send(this, "hideItem", &[])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_fastHideTime", Number(3000.0))?;
        u.set(this, "_longHideTime", Number(7000.0))?;
        u.set(this, "_isHiding", Flag(true))?;
        u.set(this, "_messages", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_renderers", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_targets", u.construct(u.class("Array")?, &[])?)?;
        u.set(this, "_move", Number(0.0))?;
        u.set(
            this,
            "_hideTimer",
            u.construct(u.class("Timer")?, &[Number(500.0)])?,
        )?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(this, "_height", u.get(this, "height")?)?;
        u.set(
            this,
            "_move_tween",
            u.construct(
                u.class("scaleform.clik.motion.Tween")?,
                &[
                    Number(500.0),
                    this,
                    u.record(&[("move", Number(0.0))]),
                    u.record(&[(
                        "ease",
                        u.get(u.class("fl.transitions.easing.Strong")?, "easeOut")?,
                    )]),
                ],
            )?,
        )?;
        u.set(u.get(this, "_move_tween")?, "paused", Flag(true))?;
        u.send(
            u.get(this, "_hideTimer")?,
            "addEventListener",
            &[
                u.get(u.class("TimerEvent")?, "TIMER")?,
                u.get(this, "onTimerEvent")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod room_history {
    use super::*;
    pub const ROOM_HISTORY: Panel = Panel {
        name: "survarium.chat.RoomHistory",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("PREFIX", Kind::String),
            Field("CHANNEL", Kind::Uint),
            Field("RETRY_MS", Kind::Int),
            Field("TRIES", Kind::Int),
        ],
        instance: &[
            Field("_state", Kind::Reference),
            Field("_show", Kind::Reference),
            Method("reset", reset),
            Read("pending", get_pending),
            Method("update", update),
            Method("receive", receive),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn reset(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_state", u.record(&[("kind", u.text("waiting"))]))?;
        Ok(Undefined)
    }

    fn get_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = Flag(u.equals(u.path(this, &["_state", "kind"])?, u.text("waiting")));
            if u.truth(test) {
                test
            } else {
                {
                    let test = Flag(u.equals(u.path(this, &["_state", "kind"])?, u.text("asking")));
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(u.compare(
                            u.path(this, &["_state", "tries"])?,
                            u.get(u.class("survarium.chat.RoomHistory")?, "TRIES")?,
                            Comparison::Less,
                        ))
                    }
                }
            }
        })))
    }

    fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let now = Number(f64::from(u.int(Value::arg(args, 0))));
        let ready = Flag(u.truth(Value::arg(args, 1)));
        let send = Value::arg(args, 2);
        let nonce: Value;
        if (!(u.truth(ready))) || (send.missing()) {
            return Ok(Undefined);
        }
        if u.equals(u.path(this, &["_state", "kind"])?, u.text("waiting")) {
            nonce = u.coerce(
                u.plus(
                    u.send(
                        u.get(u.construct(u.class("Date")?, &[])?, "time")?,
                        "toString",
                        &[Number(16.0)],
                    )?,
                    u.send(
                        Number(f64::from(u.int(Number(
                            (u.number(u.send(u.class("Math")?, "random", &[])?))
                                * (u.number(u.get(u.class("uint")?, "MAX_VALUE")?)),
                        )) as u32)),
                        "toString",
                        &[Number(16.0)],
                    )?,
                ),
                Kind::String,
            );
            u.set(
                this,
                "_state",
                u.record(&[
                    ("kind", u.text("asking")),
                    (
                        "request",
                        u.plus(
                            u.get(u.class("survarium.chat.RoomHistory")?, "PREFIX")?,
                            nonce,
                        ),
                    ),
                    ("next", now),
                    ("tries", Number(0.0)),
                ]),
            )?;
        }
        if ((u.equals(u.path(this, &["_state", "kind"])?, u.text("asking")))
            && (u.compare(
                u.path(this, &["_state", "tries"])?,
                u.get(u.class("survarium.chat.RoomHistory")?, "TRIES")?,
                Comparison::Less,
            )))
            && (u.compare(
                Number(f64::from(u.int(Number(
                    (u.number(now)) - (u.number(u.path(this, &["_state", "next"])?)),
                )))),
                Number(0.0),
                Comparison::GreaterEqual,
            ))
        {
            u.set(
                u.get(this, "_state")?,
                "next",
                u.plus(
                    now,
                    u.get(u.class("survarium.chat.RoomHistory")?, "RETRY_MS")?,
                ),
            )?;
            {
                let target_obj = u.get(this, "_state")?;
                u.set(
                    target_obj,
                    "tries",
                    Number((u.number(u.get(target_obj, "tries")?)) + 1.0),
                )?
            };
            u.call(
                send,
                &[
                    u.record(&[("text", u.path(this, &["_state", "request"])?)]),
                    u.get(u.class("survarium.chat.RoomHistory")?, "CHANNEL")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn receive(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if !u.equals(
            u.get(value, "type")?,
            u.get(u.class("survarium.chat.RoomHistory")?, "CHANNEL")?,
        ) {
            return Ok(Flag(false));
        }
        if (!u.equals(u.path(this, &["_state", "kind"])?, u.text("asking")))
            || (u.equals(u.get(value, "text")?, u.path(this, &["_state", "request"])?))
        {
            return Ok(Flag(true));
        }
        if (u.equals(u.get(value, "name")?, u.text("System")))
            && (u.equals(
                u.send(u.string(u.get(value, "text")?), "charAt", &[Number(0.0)])?,
                u.text("#"),
            ))
        {
            if u.equals(
                u.get(value, "text")?,
                u.plus(u.path(this, &["_state", "request"])?, u.text(":done")),
            ) {
                u.set(this, "_state", u.record(&[("kind", u.text("done"))]))?;
            }
            return Ok(Flag(true));
        }
        u.send(this, "_show", &[value])?;
        Ok(Flag(true))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "PREFIX", u.text("#room-chat:"))?;
        u.set(this, "CHANNEL", Number(10.0))?;
        u.set(this, "RETRY_MS", Number(2000.0))?;
        u.set(this, "TRIES", Number(3.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let show = Value::arg(args, 0);
        u.set(this, "_state", u.record(&[("kind", u.text("waiting"))]))?;
        u.base_init(this, "Object", &[])?;
        u.set(this, "_show", show)?;
        Ok(Undefined)
    }
}
