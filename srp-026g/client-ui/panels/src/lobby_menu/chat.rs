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
            Field("LINKED_NAMES", Kind::Int),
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
            Method("got_message", got_message),
            Method("saidAt", said_at),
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
            Field("_linkIds", Kind::Reference),
            Field("_linkNames", Kind::Reference),
            Field("_linkOrder", Kind::Reference),
            Field("_nextLinkId", Kind::Int),
            Method("linked", linked),
            Method("linkedName", linked_name),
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
        u.send(
            u.at(
                u.path(this, &["_data", "tabs"])?,
                u.get(data, "tabs_group_id")?,
            )?,
            "push",
            &[u.record(&[
                ("id", u.get(data, "id")?),
                ("channels", u.get(data, "channels")?),
                ("name", u.get(data, "name")?),
                ("icon", u.get(data, "channel_to_send")?),
                ("closable", u.get(data, "closable")?),
                ("channel_to_send", u.get(data, "channel_to_send")?),
                ("index", u.plus(u.get(data, "id")?, Number(1.0))),
                ("bool_save_history", u.get(data, "save_history")?),
                ("tabs_group_id", u.get(data, "tabs_group_id")?),
            ])],
        )?;
        u.send(this, "invalidateChatData", &[])?;
        Ok(Undefined)
    }

    fn has_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut i: Value;
        if (!(u.truth(u.get(this, "_data")?))) || (!(u.truth(u.path(this, &["_data", "tabs"])?))) {
            return Ok(Flag(false));
        }
        let mut j = Number(0.0);

        while u.compare(
            j,
            u.path(this, &["_data", "tabs", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            i = Number(0.0);

            while u.compare(
                i,
                u.get(u.at(u.path(this, &["_data", "tabs"])?, j)?, "length")?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.at(u.path(this, &["_data", "tabs"])?, j)?, i)?, "id")?,
                    id,
                ) {
                    return Ok(Flag(true));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn remove_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let mut i: Value;
        if (!(u.truth(u.get(this, "_data")?))) || (!(u.truth(u.path(this, &["_data", "tabs"])?))) {
            return Ok(Undefined);
        }
        let mut j = Number(0.0);

        while u.compare(
            j,
            u.path(this, &["_data", "tabs", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            i = Number(0.0);

            while u.compare(
                i,
                u.get(u.at(u.path(this, &["_data", "tabs"])?, j)?, "length")?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if u.equals(
                    u.get(u.at(u.at(u.path(this, &["_data", "tabs"])?, j)?, i)?, "id")?,
                    id,
                ) {
                    u.send(
                        this,
                        "clearChannel",
                        &[u.get(u.at(u.at(u.path(this, &["_data", "tabs"])?, j)?, i)?, "id")?],
                    )?;
                    u.send(
                        u.cast(
                            u.at(u.path(this, &["_data", "tabs"])?, j)?,
                            u.class("Array")?,
                        ),
                        "splice",
                        &[i, Number(1.0)],
                    )?;
                    break;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0))));
        }
        u.send(this, "invalidateChatData", &[])?;
        Ok(Undefined)
    }

    fn got_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut j: Value;
        let mut i: Value;
        let v_date = u.send(this, "saidAt", &[value])?;
        if v_date.missing() {
            return Ok(Undefined);
        }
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

    fn said_at(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        let mut channel = Number(0.0);

        let mut digit: Value;
        let now = u.construct(u.class("Date")?, &[])?;
        'choice1: {
            let case_value = Number(f64::from(u.int(u.get(value, "type")?)));
            let choice = if case_value == Number(11.0) {
                0
            } else if case_value == Number(12.0) {
                1
            } else {
                2
            };
            if choice == 0 {
                channel = Number(f64::from(u.int(Number(1.0))));
                break 'choice1;
            }
            if choice <= 1 {
                channel = Number(f64::from(u.int(Number(10.0))));
                break 'choice1;
            }
            if choice <= 2 {
                return Ok(now);
            }
        }
        let text = u.coerce(u.string(u.get(value, "text")?), Kind::String);
        let end = Number(f64::from(u.int(u.send(text, "indexOf", &[u.text(" ")])?)));
        if (u.compare(end, Number(1.0), Comparison::Less))
            || (u.compare(end, Number(9.0), Comparison::Greater))
        {
            return Ok(Null);
        }
        let mut age = Number(0.0);
        let mut i = Number(0.0);

        while u.compare(i, end, Comparison::Less) {
            u.iteration()?;
            digit = Number(f64::from(u.int(Number(
                (u.number(u.send(text, "charCodeAt", &[i])?)) - (48.0),
            ))));
            if (u.compare(digit, Number(0.0), Comparison::Less))
                || (u.compare(digit, Number(9.0), Comparison::Greater))
            {
                return Ok(Null);
            }
            age = Number(u.number(u.plus(Number((u.number(age)) * (10.0)), digit)));
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(value, "type", channel)?;
        u.set(
            value,
            "text",
            u.send(text, "substr", &[u.plus(end, Number(1.0))])?,
        )?;
        u.construct(
            u.class("Date")?,
            &[Number(
                (u.number(u.send(now, "getTime", &[])?)) - ((u.number(age)) * (1000.0)),
            )],
        )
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
        let channels = Value::arg(args, 0);

        let mut i = Number(0.0);

        while u.compare(i, u.get(channels, "length")?, Comparison::Less) {
            u.iteration()?;
            u.set(u.at(channels, i)?, "index", u.plus(i, Number(1.0)))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(u.get(this, "_data")?, "channels_data", channels)?;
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

    fn linked(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let name = u.coerce(Value::arg(args, 0), Kind::String);
        let sub_name = u.coerce(Value::arg(args, 1), Kind::String);

        let gone: Value;
        let mut id = u.at(u.get(this, "_linkIds")?, u.plus(u.text("@"), name))?;
        if id == Undefined {
            id = {
                let prior = u.get(this, "_nextLinkId")?;
                u.set(this, "_nextLinkId", Number((u.number(prior)) + 1.0))?;
                prior
            };
            u.put(u.get(this, "_linkIds")?, u.plus(u.text("@"), name), id)?;
            u.put(u.get(this, "_linkNames")?, id, name)?;
            if u.compare(
                u.path(this, &["_linkOrder", "length"])?,
                u.get(u.class("survarium.chat.Chat")?, "LINKED_NAMES")?,
                Comparison::GreaterEqual,
            ) {
                gone = Number(f64::from(u.int(u.send(
                    u.get(this, "_linkOrder")?,
                    "shift",
                    &[],
                )?)));
                u.remove(
                    u.get(this, "_linkIds")?,
                    u.plus(u.text("@"), u.at(u.get(this, "_linkNames")?, gone)?),
                )?;
                u.remove(u.get(this, "_linkNames")?, gone)?;
            }
        } else {
            u.send(
                u.get(this, "_linkOrder")?,
                "splice",
                &[
                    u.send(u.get(this, "_linkOrder")?, "indexOf", &[id])?,
                    Number(1.0),
                ],
            )?;
        }
        u.send(u.get(this, "_linkOrder")?, "push", &[id])?;
        Ok(u.coerce(
            u.add(&[
                u.text("<a href='event:"),
                sub_name,
                u.text(":"),
                id,
                u.text("'>"),
                u.send(u.class("survarium.Util")?, "escapeHtml", &[name])?,
                u.text(": </a>"),
            ]),
            Kind::String,
        ))
    }

    fn linked_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let id = u.coerce(Value::arg(args, 0), Kind::String);

        let name = if u.truth(u.send(u.pattern("^[0-9]+$", "")?, "test", &[id])?) {
            u.at(u.get(this, "_linkNames")?, Number(f64::from(u.int(id))))?
        } else {
            Undefined
        };
        Ok(u.coerce(
            if name == Undefined {
                Null
            } else {
                u.string(name)
            },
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
        u.set(this, "LINKED_NAMES", Number(2048.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_messages", u.list(&[]))?;
        u.set(this, "_channels", u.list(&[]))?;
        u.set(this, "_style", u.construct(u.class("StyleSheet")?, &[])?)?;
        u.set(this, "_data", u.construct(u.class("Object")?, &[])?)?;
        u.set(this, "_nline", u.text("\x0a"))?;
        u.set(this, "_linkIds", u.construct(u.class("Dictionary")?, &[])?)?;
        u.set(
            this,
            "_linkNames",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(this, "_linkOrder", u.list(&[]))?;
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

pub mod lobby_chat {
    use super::*;
    pub const LOBBY_CHAT: Panel = Panel {
        name: "survarium.chat.LobbyChat",
        base: "survarium.chat.Chat",
        interfaces: &[],
        shared: &[
            Field("HIDDEN", Kind::Int),
            Field("BEHIND", Kind::Int),
            Field("ON_TOP", Kind::Int),
            Field("CLEAR_IGNORE_CALLS", Kind::Int),
        ],
        instance: &[
            Field("_def_tab_width", Kind::Uint),
            Field("_def_tab_height", Kind::Uint),
            Field("_start_tab_shiftX", Kind::Uint),
            Field("_start_tab_shiftY", Kind::Uint),
            Field("_min_tab_width", Kind::Int),
            Field("_min_tab_height", Kind::Int),
            Field("_max_tab_width", Kind::Int),
            Field("_max_tab_height", Kind::Int),
            Field("_def_font_size", Kind::Uint),
            Field("_def_font_size_big", Kind::Uint),
            Field("_fontScale", Kind::Number),
            Field("_tapPageRenderer", Kind::Reference),
            Field("_press", Kind::Reference),
            Field("_friends", Kind::Reference),
            Field("_lastIdx", Kind::Int),
            Field("_was_last", Kind::Boolean),
            Field("_lastName", Kind::String),
            Field("_changed", Kind::Boolean),
            Field("_last_index", Kind::Int),
            Field("_ignore_changed", Kind::Boolean),
            Field("_callCount", Kind::Int),
            Field("_selectedIndex", Kind::Int),
            Field("_tabs", Kind::Reference),
            Field("_wasSelected", Kind::Boolean),
            Method("scrollTabsToLastMessage", scroll_tabs_to_last_message),
            Method("ingnoreFoucOut", ingnore_fouc_out),
            Write("tapPageRenderer", set_tap_page_renderer),
            Method("setMode", set_mode),
            Method("setPlayers", set_players),
            Method("checkStatusIcon", check_status_icon),
            Method("focusTab", focus_tab),
            Method("submitText", submit_text),
            Method("clearChannel", clear_channel),
            Method("unfocusTab", unfocus_tab),
            Method("onTabPress", on_tab_press),
            Method("under", under),
            Method("placeOf", place_of),
            Method("shownOver", shown_over),
            Method("onTabIndexClick", on_tab_index_click),
            Method("getTabIndex", get_tab_index),
            Method("onTabIndexChange", on_tab_index_change),
            Method("handleFocusOut", handle_focus_out),
            Method("onRenderFocus", on_render_focus),
            Method("onClearSelectionFocus", on_clear_selection_focus),
            Method("clearIngnore", clear_ingnore),
            Method("clearChanged", clear_changed),
            Method("get_styled_text", get_styled_text),
            Method("configUI", config_ui),
            Method("invalidateChatData", invalidate_chat_data),
            Method("draw", draw),
            Method("findAppropriateTab", find_appropriate_tab),
            Method("onStageResize", on_stage_resize),
            Method("updateTabs", update_tabs),
            Method("blinkTab", blink_tab),
            Method("hideTab", hide_tab),
            Method("onClose", on_close),
            Method("onTxClick", on_tx_click),
            Method("clickLinkHandlerDouble", click_link_handler_double),
            Method("clickLinkHandler", click_link_handler),
            Method("flagPlayer", flag_player),
            Method("addToSquad", add_to_squad),
            Method("addToFriend", add_to_friend),
            Method("addToIgnore", add_to_ignore),
            Method("privateMessage", private_message),
            Method("roomLine", room_line),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn scroll_tabs_to_last_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut tab: Value;

        if u.equals(u.get(this, "_activeMode")?, Number(-1.0)) {
            return Ok(Undefined);
        }
        let mode_tabs = u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?;
        if !(u.truth(mode_tabs)) {
            return Ok(Undefined);
        }
        let tab_count = Number(f64::from(u.int(u.get(mode_tabs, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, tab_count, Comparison::Less) {
            u.iteration()?;
            tab = u.at(u.get(this, "_tabs")?, u.get(u.at(mode_tabs, i)?, "id")?)?;
            if u.truth(tab) {
                u.send(tab, "scrollToBottom", &[])?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn ingnore_fouc_out(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.get(this, "_activeTab")?, Number(-1.0)) {
            return Ok(Undefined);
        }
        let tab = u.at(
            u.get(this, "_tabs")?,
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
        )?;
        if u.truth(tab) {
            u.set(tab, "ignoreFocus", Flag(true))?;
        }
        Ok(Undefined)
    }

    fn set_tap_page_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_tapPageRenderer", value)?;
        u.send(
            u.get(this, "_tapPageRenderer")?,
            "addEventListener",
            &[
                u.text("buttonPress"),
                u.get(this, "onTabPress")?,
                Flag(false),
            ],
        )?;
        u.send(
            u.get(this, "_tapPageRenderer")?,
            "addEventListener",
            &[
                u.text("buttonClick"),
                u.get(this, "onTabIndexClick")?,
                Flag(false),
            ],
        )?;
        u.send(
            u.get(this, "_tapPageRenderer")?,
            "addEventListener",
            &[
                u.text("clikIndexChange"),
                u.get(this, "onTabIndexChange")?,
                Flag(false),
            ],
        )?;
        Ok(Undefined)
    }

    fn set_mode(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mode = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        u.send(this, "clearTabs", &[])?;
        u.set(this, "_activeMode", mode)?;
        u.send(this, "updateChatSize", &[])?;
        Ok(Undefined)
    }

    fn set_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);

        let mut tab: Value;

        u.set(this, "_friends", players)?;
        if (u.equals(u.get(this, "_activeMode")?, Number(-1.0))) || (!(u.truth(players))) {
            return Ok(Undefined);
        }
        let mode_tabs = u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?;
        if !(u.truth(mode_tabs)) {
            return Ok(Undefined);
        }
        let tab_count = Number(f64::from(u.int(u.get(mode_tabs, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, tab_count, Comparison::Less) {
            u.iteration()?;
            tab = u.at(u.get(this, "_tabs")?, u.get(u.at(mode_tabs, i)?, "id")?)?;
            u.send(this, "checkStatusIcon", &[tab])?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn check_status_icon(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab = Value::arg(args, 0);
        let tab_data: Value;
        let player_name: Value;
        let mut i: Value;
        let status: Value;
        let is_online: Value;
        if (u.truth(tab)) && (u.truth(u.get(this, "_friends")?)) {
            u.set(u.get(tab, "statusIndicator")?, "visible", Flag(false))?;
            u.set(u.get(tab, "text_inpput")?, "enabled", Flag(true))?;
            tab_data = u.send(tab, "getData", &[])?;
            if !(u.truth(tab_data)) {
                return Ok(Undefined);
            }
            player_name = u.coerce(u.get(tab_data, "name")?, Kind::String);
            i = Number(0.0);

            while u.compare(i, u.path(this, &["_friends", "length"])?, Comparison::Less) {
                u.iteration()?;
                if u.equals(
                    player_name,
                    u.get(u.at(u.get(this, "_friends")?, i)?, "name")?,
                ) {
                    status = Number(f64::from(
                        u.int(u.get(u.at(u.get(this, "_friends")?, i)?, "status")?),
                    ));
                    is_online = Flag(u.truth({
                        let test = {
                            let test = Flag(u.equals(status, Number(0.0)));
                            if u.truth(test) {
                                test
                            } else {
                                Flag(u.equals(status, Number(1.0)))
                            }
                        };
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(status, Number(3.0)))
                        }
                    }));
                    u.send(
                        u.get(tab, "statusIndicator")?,
                        "gotoAndStop",
                        &[if u.truth(is_online) {
                            u.text("online")
                        } else {
                            u.text("offline")
                        }],
                    )?;
                    u.set(
                        u.get(tab, "statusIndicator")?,
                        "tipData",
                        u.record(&[(
                            "name",
                            u.send(
                                u.class("survarium.friends.FriendsMenu")?,
                                "getStatus",
                                &[status],
                            )?,
                        )]),
                    )?;
                    u.set(u.get(tab, "statusIndicator")?, "visible", Flag(true))?;
                    u.set(u.get(tab, "text_inpput")?, "enabled", is_online)?;
                    return Ok(Undefined);
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        Ok(Undefined)
    }

    fn focus_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        u.base_send(this, "survarium.chat.Chat", "focusTab", &[tab_id])?;
        let count = Number(f64::from(
            u.int(u.path(this, &["_tapPageRenderer", "dataProvider", "length"])?),
        ));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                u.get(
                    u.at(u.path(this, &["_tapPageRenderer", "dataProvider"])?, i)?,
                    "id",
                )?,
                tab_id,
            ) {
                u.set(this, "_selectedIndex", i)?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        if (u.truth(u.get(this, "_tapPageRenderer")?))
            && (!u.equals(
                u.path(this, &["_tapPageRenderer", "selectedIndex"])?,
                u.get(this, "_selectedIndex")?,
            ))
        {
            u.set(
                u.get(this, "_tapPageRenderer")?,
                "selectedIndex",
                u.get(this, "_selectedIndex")?,
            )?;
            if (u.truth(u.at(u.get(this, "_tabs")?, tab_id)?))
                && (!(u.truth(u.path(this, &["stage", "focus"])?)))
            {
                u.set(
                    u.get(this, "stage")?,
                    "focus",
                    u.at(u.get(this, "_tabs")?, tab_id)?,
                )?;
            }
        }
        Ok(Undefined)
    }

    fn submit_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((u.equals(u.get(this, "_activeTab")?, Number(-1.0)))
            || (!(u.truth(u.get(this, "_data")?))))
            || (!(u.truth(u.path(this, &["_data", "tabs"])?)))
        {
            return Ok(Undefined);
        }
        let tab = u.at(
            u.get(this, "_tabs")?,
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
        )?;
        if u.truth(tab) {
            u.send(tab, "submitText", &[])?;
        }
        Ok(Undefined)
    }

    fn clear_channel(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let channel_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let tab: Value;
        u.put(u.get(this, "_messages")?, channel_id, u.text(""))?;
        if u.truth(u.at(u.get(this, "_tabs")?, channel_id)?) {
            tab = u.at(u.get(this, "_tabs")?, channel_id)?;
            u.send(
                u.path(tab, &["text_chat", "textField"])?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "CLICK")?,
                    u.get(this, "onTxClick")?,
                ],
            )?;
            u.send(
                u.path(tab, &["text_chat", "textField"])?,
                "removeEventListener",
                &[
                    u.get(u.class("TextEvent")?, "LINK")?,
                    u.get(this, "clickLinkHandler")?,
                ],
            )?;
            u.send(
                u.path(tab, &["text_chat", "textField"])?,
                "removeEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                    u.get(this, "clickLinkHandlerDouble")?,
                ],
            )?;
            u.send(
                tab,
                "removeEventListener",
                &[u.get(u.class("Event")?, "CLOSE")?, u.get(this, "hideTab")?],
            )?;
            u.send(tab, "clear", &[])?;
            u.send(u.get(this, "parent")?, "removeChild", &[tab])?;
            if (u.compare(
                u.get(this, "_selectedIndex")?,
                Number(-1.0),
                Comparison::Greater,
            )) && (u.equals(
                u.get(
                    u.at(
                        u.at(
                            u.path(this, &["_data", "tabs"])?,
                            u.get(this, "_activeMode")?,
                        )?,
                        u.get(this, "_selectedIndex")?,
                    )?,
                    "id",
                )?,
                channel_id,
            )) {
                u.set(
                    u.get(this, "_tapPageRenderer")?,
                    "selectedIndex",
                    Number(-1.0),
                )?;
                u.set(this, "_activeTab", Number(-1.0))?;
                u.set(this, "_selectedIndex", Number(-1.0))?;
            }
            u.remove(u.get(this, "_tabs")?, channel_id)?;
        }
        Ok(Undefined)
    }

    fn unfocus_tab(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_activeTab", Number(-1.0))?;
        u.set(this, "_selectedIndex", Number(-1.0))?;
        if (u.truth(u.get(this, "_tapPageRenderer")?))
            && (!u.equals(
                u.path(this, &["_tapPageRenderer", "selectedIndex"])?,
                u.get(this, "_selectedIndex")?,
            ))
        {
            u.set(
                u.get(this, "_tapPageRenderer")?,
                "selectedIndex",
                u.get(this, "_selectedIndex")?,
            )?;
        }
        Ok(Undefined)
    }

    fn on_tab_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let button = u.cast(
            u.get(event, "target")?,
            u.class("scaleform.clik.controls.Button")?,
        );
        if (button.missing()) || (!(u.truth(u.get(button, "data")?))) {
            u.set(this, "_press", Null)?;
            return Ok(Undefined);
        }
        let id = Number(f64::from(
            u.int(Number(f64::from(u.int(u.path(button, &["data", "id"])?)))),
        ));
        u.set(
            this,
            "_press",
            u.record(&[
                ("id", id),
                (
                    "place",
                    u.send(this, "placeOf", &[u.at(u.get(this, "_tabs")?, id)?])?,
                ),
            ]),
        )?;
        Ok(Undefined)
    }

    fn under_callback(u: &dyn Ui, outer: Value, args: &[Value]) -> Reply {
        let a = Value::arg(args, 0);
        let b = Value::arg(args, 1);
        Ok(Number(f64::from(u.int(Number(
            (u.number(u.send(u.get(outer, "layer")?, "getChildIndex", &[a])?))
                - (u.number(u.send(u.get(outer, "layer")?, "getChildIndex", &[b])?)),
        )))))
    }

    fn under(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this), ("layer", Null)]);
        let window = Value::arg(args, 0);

        let mut tab: Value;
        u.set(scope, "layer", u.get(window, "parent")?)?;
        if u.get(scope, "layer")?.missing() {
            return Ok(Undefined);
        }
        let over = u.list(&[]);
        {
            let iteration_values = u.get(this, "_tabs")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tab = u.at(iteration_values, key_of)?;
                if ((!tab.missing()) && (u.equals(u.get(tab, "parent")?, u.get(scope, "layer")?)))
                    && (u.compare(
                        u.send(u.get(scope, "layer")?, "getChildIndex", &[tab])?,
                        u.send(u.get(scope, "layer")?, "getChildIndex", &[window])?,
                        Comparison::Greater,
                    ))
                {
                    u.send(over, "push", &[tab])?;
                }
            }
        }
        u.send(over, "sort", &[u.bind(scope, under_callback)])?;
        {
            let iteration_values = over;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tab = u.at(iteration_values, key_of)?;
                u.send(
                    u.get(scope, "layer")?,
                    "setChildIndex",
                    &[
                        tab,
                        u.send(u.get(scope, "layer")?, "getChildIndex", &[window])?,
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn place_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab = Value::arg(args, 0);

        let mut over: Value;
        if ((tab.missing()) || (!(u.truth(u.get(tab, "visible")?))))
            || (u.get(tab, "parent")?.missing())
        {
            return Ok(Number(f64::from(
                u.int(u.get(u.class("survarium.chat.LobbyChat")?, "HIDDEN")?),
            )));
        }
        let layer = u.get(tab, "parent")?;
        let area = u.send(tab, "getBounds", &[u.get(this, "stage")?])?;
        let mut i = Number(f64::from(
            u.int(u.plus(u.send(layer, "getChildIndex", &[tab])?, Number(1.0))),
        ));

        while u.compare(i, u.get(layer, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            over = u.send(layer, "getChildAt", &[i])?;
            if (!u.equals(u.get(over, "name")?, u.text("stageLayer")))
                && (u.truth(u.send(this, "shownOver", &[over, area])?))
            {
                return Ok(Number(f64::from(
                    u.int(u.get(u.class("survarium.chat.LobbyChat")?, "BEHIND")?),
                )));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Number(f64::from(u.int(
            u.get(u.class("survarium.chat.LobbyChat")?, "ON_TOP")?,
        ))))
    }

    fn shown_over(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let thing = Value::arg(args, 0);
        let area = Value::arg(args, 1);

        if ((!(u.truth(u.get(thing, "visible")?)))
            || (u.compare(u.get(thing, "alpha")?, Number(0.0), Comparison::LessEqual)))
            || (!(u.truth(u.send(
                u.send(thing, "getBounds", &[u.get(this, "stage")?])?,
                "intersects",
                &[area],
            )?)))
        {
            return Ok(Flag(false));
        }
        let box_ = u.cast(thing, u.class("DisplayObjectContainer")?);
        if (box_.missing()) || (u.equals(u.get(box_, "numChildren")?, Number(0.0))) {
            return Ok(Flag(true));
        }
        let mut i = Number(0.0);

        while u.compare(i, u.get(box_, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            if u.truth(u.send(
                this,
                "shownOver",
                &[u.send(box_, "getChildAt", &[i])?, area],
            )?) {
                return Ok(Flag(true));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn on_tab_index_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let press = u.get(this, "_press")?;
        u.set(this, "_press", Null)?;
        if ((!(u.truth(u.path(event, &["target", "data"])?))) || (press.missing()))
            || (!u.equals(
                u.get(press, "id")?,
                u.path(event, &["target", "data", "id"])?,
            ))
        {
            return Ok(Undefined);
        }
        let tab = u.at(u.get(this, "_tabs")?, u.get(press, "id")?)?;
        if !(u.truth(tab)) {
            return Ok(Undefined);
        }
        if u.equals(
            u.get(press, "place")?,
            u.get(u.class("survarium.chat.LobbyChat")?, "ON_TOP")?,
        ) {
            u.set(tab, "visible", Flag(false))?;
            u.set(u.get(this, "stage")?, "focus", Null)?;
            u.send(this, "unfocusTab", &[])?;
        } else {
            if u.equals(
                u.get(press, "place")?,
                u.get(u.class("survarium.chat.LobbyChat")?, "HIDDEN")?,
            ) {
                u.send(tab, "scrollToBottom", &[])?;
            }
            u.set(tab, "visible", Flag(true))?;
            u.send(u.get(this, "parent")?, "addChild", &[tab])?;
            if u.path(this, &["stage", "focus"])?.missing() {
                u.set(
                    u.get(this, "stage")?,
                    "focus",
                    u.path(tab, &["text_inpput", "textField"])?,
                )?;
            }
            u.set(u.get(tab, "text_inpput")?, "text", u.text(""))?;
        }
        u.send(this, "clearIngnore", &[Null, Flag(true)])?;
        Ok(Undefined)
    }

    fn get_tab_index(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_id = Number(f64::from(u.int(Value::arg(args, 0))));

        let count = Number(f64::from(u.int(u.get(
            u.at(
                u.path(this, &["_data", "tabs"])?,
                u.get(this, "_activeMode")?,
            )?,
            "length",
        )?)));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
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
                tab_id,
            ) {
                return Ok(Number(f64::from(u.int(i))));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Number(f64::from(u.int(Number(-1.0)))))
    }

    fn on_tab_index_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let has_focus: Value;
        let mut tab_index = Number(f64::from(u.int(u.get(event, "index")?)));
        if u.truth(u.get(event, "data")?) {
            tab_index = Number(f64::from(u.int(u.send(
                this,
                "getTabIndex",
                &[u.path(event, &["data", "id"])?],
            )?)));
        }
        if (u.equals(u.get(event, "index")?, Number(-1.0)))
            || (((u.truth(u.get(this, "_wasSelected")?))
                && (u.truth(u.get(this, "_ignore_changed")?)))
                && (u.equals(u.get(event, "index")?, u.get(this, "_last_index")?)))
        {
            u.set(this, "_wasSelected", Flag(true))?;
            u.send(
                u.get(this, "_tapPageRenderer")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "clearIngnore")?,
                ],
            )?;
            return Ok(Undefined);
        }
        u.send(
            u.get(this, "_tapPageRenderer")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "clearIngnore")?,
            ],
        )?;
        if (!(u.truth(u.get(this, "_ignore_changed")?)))
            || (!u.equals(tab_index, u.get(this, "_last_index")?))
        {
            u.set(this, "_changed", Flag(true))?;
            u.send(
                u.get(this, "_tapPageRenderer")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "EXIT_FRAME")?,
                    u.get(this, "clearChanged")?,
                ],
            )?;
        } else {
            u.set(this, "_ignore_changed", Flag(false))?;
        }
        u.set(this, "_activeTab", tab_index)?;
        u.set(this, "_selectedIndex", u.get(event, "index")?)?;
        if (u.truth(u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?)) && (u.truth(u.at(
            u.at(
                u.path(this, &["_data", "tabs"])?,
                u.get(this, "_activeMode")?,
            )?,
            tab_index,
        )?)) {
            _ = Number(u.number(u.get(
                u.at(
                    u.at(
                        u.path(this, &["_data", "tabs"])?,
                        u.get(this, "_activeMode")?,
                    )?,
                    tab_index,
                )?,
                "id",
            )?));
        } else {
            return Ok(Undefined);
        }
        let tab = u.at(
            u.get(this, "_tabs")?,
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
        )?;
        if u.truth(tab) {
            if !(u.truth(u.get(tab, "visible")?)) {
                u.send(tab, "scrollToBottom", &[])?;
            }
            u.set(tab, "visible", Flag(true))?;
            u.send(u.get(this, "parent")?, "addChild", &[tab])?;
            if ((u.truth(u.path(this, &["stage", "focus"])?))
                && (!(u.truth(u.send(tab, "contains", &[u.path(this, &["stage", "focus"])?])?))))
                || (!(u.truth(u.path(this, &["stage", "focus"])?)))
            {
                has_focus = Flag(!u.path(this, &["stage", "focus"])?.missing());
                if !(u.truth(has_focus)) {
                    u.set(
                        u.get(this, "stage")?,
                        "focus",
                        u.path(tab, &["text_inpput", "textField"])?,
                    )?;
                } else {
                    u.send(tab, "focusTextInput", &[])?;
                }
                u.send(this, "clearIngnore", &[Null, Flag(true)])?;
            }
        }
        u.set(this, "_last_index", tab_index)?;
        Ok(Undefined)
    }

    fn handle_focus_out(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        _ = u.cast(
            u.get(event, "currentTarget")?,
            u.class("survarium.chat.LobbyChatTab")?,
        );
        if !(u.truth(u.send(
            this,
            "hasEventListener",
            &[u.get(u.class("Event")?, "RENDER")?],
        )?)) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "RENDER")?,
                    u.get(this, "onRenderFocus")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn on_render_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);

        u.send(
            this,
            "removeEventListener",
            &[u.get(event, "type")?, u.get(this, "onRenderFocus")?],
        )?;
        if u.equals(u.get(this, "_activeTab")?, Number(-1.0)) {
            return Ok(Undefined);
        }
        let tab = u.at(
            u.get(this, "_tabs")?,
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
        )?;
        if u.truth(u.get(this, "_changed")?) {
            return Ok(Undefined);
        }
        if (!(u.truth(u.path(this, &["stage", "focus"])?)))
            || ((!(u.truth(u.send(tab, "contains", &[u.path(this, &["stage", "focus"])?])?)))
                && (!u.equals(tab, u.path(this, &["stage", "focus"])?)))
        {
            if !(u.truth(u.path(this, &["stage", "focus"])?)) {
                u.send(this, "onClearSelectionFocus", &[])?;
            } else {
                u.send(
                    tab,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "RENDER")?,
                        u.get(this, "onClearSelectionFocus")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn on_clear_selection_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);
        let tab: Value;
        if u.truth(event) {
            tab = u.cast(
                u.get(event, "currentTarget")?,
                u.class("survarium.chat.LobbyChatTab")?,
            );
            u.send(
                tab,
                "removeEventListener",
                &[u.get(event, "type")?, u.get(this, "onClearSelectionFocus")?],
            )?;
        }
        u.set(this, "_ignore_changed", Flag(true))?;
        u.send(this, "unfocusTab", &[])?;
        Ok(Undefined)
    }

    fn clear_ingnore(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);
        let force = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(false))));
        u.set(
            this,
            "_callCount",
            u.plus(u.get(this, "_callCount")?, Number(1.0)),
        )?;
        if (u.equals(
            u.get(this, "_callCount")?,
            u.get(u.class("survarium.chat.LobbyChat")?, "CLEAR_IGNORE_CALLS")?,
        )) || (u.truth(force))
        {
            if u.truth(event) {
                u.send(
                    u.get(this, "_tapPageRenderer")?,
                    "removeEventListener",
                    &[u.get(event, "type")?, u.get(this, "clearIngnore")?],
                )?;
            }
            u.set(this, "_wasSelected", Flag(false))?;
            u.set(this, "_callCount", Number(0.0))?;
            if !(u.truth(force)) {
                u.set(this, "_changed", Flag(false))?;
            }
            u.set(this, "_last_index", Number(-1.0))?;
        }
        Ok(Undefined)
    }

    fn clear_changed(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);
        u.send(
            u.get(this, "_tapPageRenderer")?,
            "removeEventListener",
            &[u.get(event, "type")?, u.get(this, "clearChanged")?],
        )?;
        u.set(this, "_changed", Flag(false))?;
        Ok(Undefined)
    }

    fn get_styled_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message = Value::arg(args, 0);

        let is_vg: Value;
        if u.equals(
            Number(f64::from(u.int(u.get(message, "type")?))),
            Number(10.0),
        ) {
            u.send(this, "roomLine", &[message])?;
        }
        let mut name_style = u.coerce(
            u.string(if !u.get(message, "color")?.missing() {
                u.get(message, "color")?
            } else {
                u.send(this, "getColor", &[u.get(message, "type")?])?
            }),
            Kind::String,
        );
        if !(u.truth(u.get(message, "name")?)) {
            return Ok(u.coerce(
                u.add(&[
                    u.send(
                        this,
                        "styled",
                        &[
                            u.get(message, "time")?,
                            u.get(u.class("survarium.chat.Chat")?, "TIME")?,
                        ],
                    )?,
                    u.text(" "),
                    u.send(this, "styledChar", &[u.get(message, "text")?, name_style])?,
                ]),
                Kind::String,
            ));
        }
        let clan_prefix = u.coerce(
            if u.truth(u.get(message, "abbr")?) {
                u.add(&[
                    u.text("["),
                    u.send(
                        u.class("survarium.Util")?,
                        "escapeHtml",
                        &[u.get(message, "abbr")?],
                    )?,
                    u.text("] "),
                ])
            } else {
                u.text("")
            },
            Kind::String,
        );
        if u.equals(u.get(message, "type")?, Number(2.0)) {
            return Ok(u.coerce(
                u.add(&[
                    u.send(
                        this,
                        "styled",
                        &[
                            u.get(message, "time")?,
                            u.get(u.class("survarium.chat.Chat")?, "TIME")?,
                        ],
                    )?,
                    u.text(" "),
                    u.send(
                        this,
                        "styled",
                        &[
                            u.plus(
                                clan_prefix,
                                u.send(
                                    this,
                                    "linked",
                                    &[u.get(message, "name")?, u.text("messager")],
                                )?,
                            ),
                            name_style,
                        ],
                    )?,
                    u.text(" "),
                    u.send(this, "styledChar", &[u.get(message, "text")?, name_style])?,
                ]),
                Kind::String,
            ));
        }
        if (u.truth(u.get(this, "_data")?))
            && (u.equals(u.path(this, &["_data", "name"])?, u.get(message, "name")?))
        {
            return Ok(u.coerce(
                u.add(&[
                    u.send(
                        this,
                        "styled",
                        &[
                            u.get(message, "time")?,
                            u.get(u.class("survarium.chat.Chat")?, "TIME")?,
                        ],
                    )?,
                    u.text(" "),
                    u.send(
                        this,
                        "styled",
                        &[
                            u.plus(
                                clan_prefix,
                                u.send(this, "linked", &[u.get(message, "name")?, u.text("name")])?,
                            ),
                            u.get(u.class("survarium.chat.Chat")?, "PLAYER")?,
                        ],
                    )?,
                    u.text(" "),
                    u.send(
                        this,
                        "styledChar",
                        &[
                            u.get(message, "text")?,
                            u.get(u.class("survarium.chat.Chat")?, "PLAYER_TEXT")?,
                        ],
                    )?,
                ]),
                Kind::String,
            ));
        }
        _ = u.coerce(u.get(message, "name")?, Kind::String);
        let mut text_style = u.coerce(name_style, Kind::String);
        let is_admin = Flag(u.equals(
            u.send(clan_prefix, "indexOf", &[u.text("[admin]")])?,
            Number(0.0),
        ));
        if u.truth(is_admin) {
            name_style = u.text("GM");
            text_style = u.text("GMText");
        } else {
            is_vg = Flag(u.equals(
                u.send(clan_prefix, "indexOf", &[u.text("[VG]")])?,
                Number(0.0),
            ));
            if u.truth(is_vg) {
                name_style = u.text("VG");
                text_style = u.text("VGText");
            }
        }
        if u.equals(name_style, u.text("White")) {
            name_style = u.text("WhiteNickname");
        }
        Ok(u.coerce(
            u.add(&[
                u.send(
                    this,
                    "styled",
                    &[
                        u.get(message, "time")?,
                        u.get(u.class("survarium.chat.Chat")?, "TIME")?,
                    ],
                )?,
                u.text(" "),
                u.send(
                    this,
                    "styled",
                    &[
                        u.plus(
                            clan_prefix,
                            u.send(this, "linked", &[u.get(message, "name")?, u.text("name")])?,
                        ),
                        name_style,
                    ],
                )?,
                u.text(" "),
                u.send(this, "styledChar", &[u.get(message, "text")?, text_style])?,
            ]),
            Kind::String,
        ))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.chat.Chat", "configUI", &[])?;
        u.send(this, "updateChatSize", &[])?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RESIZE")?,
                u.get(this, "onStageResize")?,
                Flag(false),
                Number(-1.0),
                Flag(false),
            ],
        )?;
        Ok(Undefined)
    }

    fn invalidate_chat_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "updateTabs", &[])?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_changed", Flag(false))?;
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(this, "updateChatSize", &[])?;
            u.send(this, "size", &[])?;
        }
        if u.truth(u.get(this, "_tapPageRenderer")?) {
            u.set(
                u.get(this, "_tapPageRenderer")?,
                "selectedIndex",
                u.get(this, "_selectedIndex")?,
            )?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?)
            && (u.truth(u.get(this, "_tapPageRenderer")?))
            && (!u.equals(
                u.path(this, &["_tapPageRenderer", "selectedIndex"])?,
                u.get(this, "_selectedIndex")?,
            ))
        {
            u.set(
                u.get(this, "_tapPageRenderer")?,
                "selectedIndex",
                u.get(this, "_selectedIndex")?,
            )?;
        }
        Ok(Undefined)
    }

    fn find_appropriate_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message = Value::arg(args, 0);
        let message_text = u.coerce(Value::arg(args, 1), Kind::String);

        let mut j: Value;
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
            if !u.get(message, "tab_id")?.missing() {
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
                    u.get(message, "tab_id")?,
                ) {
                    u.send(
                        u.at(
                            u.get(this, "_tabs")?,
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
                        )?,
                        "addMessage",
                        &[message_text],
                    )?;
                    break;
                }
            } else if u.truth(u.at(
                u.at(
                    u.path(this, &["_data", "tabs"])?,
                    u.get(this, "_activeMode")?,
                )?,
                i,
            )?) {
                j = Number(0.0);

                while u.compare(
                    j,
                    u.path(
                        u.at(
                            u.at(
                                u.path(this, &["_data", "tabs"])?,
                                u.get(this, "_activeMode")?,
                            )?,
                            i,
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
                                    i,
                                )?,
                                "channels",
                            )?,
                            j,
                        )?,
                        u.get(message, "type")?,
                    ) {
                        u.send(
                            u.at(
                                u.get(this, "_tabs")?,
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
                            )?,
                            "addMessage",
                            &[message_text],
                        )?;
                        break;
                    }
                    j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn on_stage_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut tab: Value;
        let mut style: Value;
        let mut label_format: Value;
        let mut min_height: Value;
        let mut max_height: Value;
        let font_size = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.get(this, "_def_font_size")?))
                    / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
            )],
        )?)));
        let big_font_size = Number(f64::from(u.int(u.send(
            u.class("Math")?,
            "ceil",
            &[Number(
                (u.number(u.get(this, "_def_font_size_big")?))
                    / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
            )],
        )?)));
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_style", "styleNames", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            style = u.send(
                u.get(this, "_style")?,
                "getStyle",
                &[u.at(u.path(this, &["_style", "styleNames"])?, i)?],
            )?;
            u.set(style, "fontSize", font_size)?;
            u.send(
                u.get(this, "_style")?,
                "setStyle",
                &[u.at(u.path(this, &["_style", "styleNames"])?, i)?, style],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        let line_height = Number(
            (u.number(u.plus(font_size, Number(2.0)))) * (u.number(u.get(this, "_fontScale")?)),
        );
        {
            let iteration_values = u.get(this, "_tabs")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                tab = u.at(iteration_values, key_of)?;
                min_height = Number(f64::from(u.int(u.plus(
                    Number(
                        (f64::from(u.int(Number(
                            ((u.number(u.get(this, "_min_tab_height")?)) - (82.0))
                                / (u.number(line_height)),
                        )))) * (u.number(line_height)),
                    ),
                    Number(82.0),
                ))));
                max_height = Number(f64::from(u.int(u.plus(
                    Number(
                        (f64::from(u.int(Number(
                            ((u.number(u.get(this, "_max_tab_width")?)) - (82.0))
                                / (u.number(line_height)),
                        )))) * (u.number(line_height)),
                    ),
                    Number(82.0),
                ))));
                u.send(
                    tab,
                    "setSizeLimits",
                    &[
                        u.get(this, "_min_tab_width")?,
                        min_height,
                        u.get(this, "_max_tab_width")?,
                        max_height,
                    ],
                )?;
                u.set(
                    tab,
                    "height",
                    u.plus(
                        Number(
                            (f64::from(u.int(Number(
                                ((u.number(u.get(tab, "height")?)) - (82.0))
                                    / (u.number(line_height)),
                            )))) * (u.number(line_height)),
                        ),
                        Number(82.0),
                    ),
                )?;
                u.set(
                    tab,
                    "x",
                    Number(
                        ((u.number(u.get(u.class("MainScene")?, "stageWidth")?))
                            - (u.number(u.get(tab, "width")?)))
                            - (u.number(u.get(this, "_start_tab_shiftX")?)),
                    ),
                )?;
                u.set(
                    tab,
                    "y",
                    Number(
                        ((u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                            - (u.number(u.get(tab, "height")?)))
                            - (u.number(u.get(this, "_start_tab_shiftY")?)),
                    ),
                )?;
                u.send(tab, "prepareToResize", &[])?;
                u.set(
                    u.path(tab, &["text_chat", "textField"])?,
                    "text",
                    u.text(""),
                )?;
                u.send(u.get(tab, "text_chat")?, "invalidate", &[])?;
                u.set(u.get(tab, "text_inpput")?, "textSize", font_size)?;
                label_format = u.send(
                    u.path(tab, &["labelTextField", "textField"])?,
                    "getTextFormat",
                    &[],
                )?;
                u.set(label_format, "size", big_font_size)?;
                u.set(
                    u.path(tab, &["labelTextField", "textField"])?,
                    "defaultTextFormat",
                    label_format,
                )?;
                u.send(
                    u.path(tab, &["labelTextField", "textField"])?,
                    "setTextFormat",
                    &[label_format],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn update_tabs(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut tab: Value;

        let mut tab_data: Value;
        let mut new_tab: Value;
        let mut font_size: Value;
        let mut big_font_size: Value;
        let mut line_height: Value;
        let mut min_height: Value;
        let mut max_height: Value;
        let mut label_format: Value;
        if u.equals(u.get(this, "_activeMode")?, Number(-1.0)) {
            return Ok(Undefined);
        }
        let mode_tabs = u.at(
            u.path(this, &["_data", "tabs"])?,
            u.get(this, "_activeMode")?,
        )?;
        if !(u.truth(mode_tabs)) {
            return Ok(Undefined);
        }
        let tab_count = Number(f64::from(u.int(u.get(mode_tabs, "length")?) as u32));
        let mut unhandled_count = Number(0.0);
        let mut i = Number(0.0);

        while u.compare(i, tab_count, Comparison::Less) {
            u.iteration()?;
            tab = u.at(u.get(this, "_tabs")?, u.get(u.at(mode_tabs, i)?, "id")?)?;
            if (u.truth(tab)) && (!(u.truth(u.get(tab, "handled")?))) {
                unhandled_count = Number(f64::from(
                    u.int(Number((u.number(unhandled_count)) + 1.0)) as u32,
                ));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        let cascade_step = Number(f64::from(u.int(Number(30.0)) as u32));
        let tab_class = u.cast(
            u.builtin(Builtin::Definition, &[u.text("SrvChatTab")])?,
            u.class("Class")?,
        );
        let mut j = Number(0.0);

        while u.compare(j, tab_count, Comparison::Less) {
            u.iteration()?;
            tab_data = u.at(mode_tabs, j)?;
            tab = u.at(u.get(this, "_tabs")?, u.get(tab_data, "id")?)?;
            if (u.truth(tab_data)) && (!(u.truth(tab))) {
                new_tab = u.construct(tab_class, &[])?;
                font_size = Number(f64::from(u.int(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.get(this, "_def_font_size")?))
                            / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
                    )],
                )?)));
                big_font_size = Number(f64::from(u.int(u.send(
                    u.class("Math")?,
                    "ceil",
                    &[Number(
                        (u.number(u.get(this, "_def_font_size_big")?))
                            / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
                    )],
                )?)));
                line_height = Number(
                    (u.number(u.plus(font_size, Number(2.0))))
                        * (u.number(u.get(this, "_fontScale")?)),
                );
                u.set(new_tab, "width", u.get(this, "_def_tab_width")?)?;
                u.set(
                    new_tab,
                    "height",
                    u.plus(
                        Number(
                            (f64::from(u.int(Number(
                                ((u.number(u.get(this, "_def_tab_height")?)) - (82.0))
                                    / (u.number(line_height)),
                            )))) * (u.number(line_height)),
                        ),
                        Number(82.0),
                    ),
                )?;
                min_height = Number(f64::from(u.int(u.plus(
                    Number(
                        (f64::from(u.int(Number(
                            ((u.number(u.get(this, "_min_tab_height")?)) - (82.0))
                                / (u.number(line_height)),
                        )))) * (u.number(line_height)),
                    ),
                    Number(82.0),
                ))));
                max_height = Number(f64::from(u.int(u.plus(
                    Number(
                        (f64::from(u.int(Number(
                            ((u.number(u.get(this, "_max_tab_width")?)) - (82.0))
                                / (u.number(line_height)),
                        )))) * (u.number(line_height)),
                    ),
                    Number(82.0),
                ))));
                u.send(
                    new_tab,
                    "setSizeLimits",
                    &[
                        u.get(this, "_min_tab_width")?,
                        min_height,
                        u.get(this, "_max_tab_width")?,
                        max_height,
                    ],
                )?;
                u.set(
                    new_tab,
                    "x",
                    Number(
                        (((u.number(u.get(u.class("MainScene")?, "stageWidth")?))
                            - (u.number(u.get(new_tab, "width")?)))
                            - (40.0))
                            - ((u.number(unhandled_count)) * (u.number(cascade_step))),
                    ),
                )?;
                u.set(
                    new_tab,
                    "y",
                    Number(
                        (((u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                            - (u.number(u.get(new_tab, "height")?)))
                            - (70.0))
                            - ((u.number(unhandled_count)) * (u.number(cascade_step))),
                    ),
                )?;
                if u.truth(unhandled_count) {
                    unhandled_count = Number(f64::from(
                        u.int(Number((u.number(unhandled_count)) - 1.0)) as u32,
                    ));
                }
                u.send(
                    u.path(new_tab, &["text_chat", "textField"])?,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "CLICK")?,
                        u.get(this, "onTxClick")?,
                    ],
                )?;
                u.send(
                    u.path(new_tab, &["text_chat", "textField"])?,
                    "addEventListener",
                    &[
                        u.get(u.class("TextEvent")?, "LINK")?,
                        u.get(this, "clickLinkHandler")?,
                    ],
                )?;
                u.send(
                    u.path(new_tab, &["text_chat", "textField"])?,
                    "addEventListener",
                    &[
                        u.get(u.class("MouseEvent")?, "DOUBLE_CLICK")?,
                        u.get(this, "clickLinkHandlerDouble")?,
                    ],
                )?;
                u.set(
                    u.path(new_tab, &["text_chat", "textField"])?,
                    "text",
                    u.text(""),
                )?;
                u.send(u.get(new_tab, "text_chat")?, "invalidate", &[])?;
                u.set(u.get(new_tab, "text_inpput")?, "textSize", font_size)?;
                label_format = u.send(
                    u.path(new_tab, &["labelTextField", "textField"])?,
                    "getTextFormat",
                    &[],
                )?;
                u.set(label_format, "size", big_font_size)?;
                u.set(
                    u.path(new_tab, &["labelTextField", "textField"])?,
                    "defaultTextFormat",
                    label_format,
                )?;
                u.send(
                    u.path(new_tab, &["labelTextField", "textField"])?,
                    "setTextFormat",
                    &[label_format],
                )?;
                u.send(
                    new_tab,
                    "addEventListener",
                    &[u.get(u.class("Event")?, "CLOSE")?, u.get(this, "hideTab")?],
                )?;
                u.send(
                    new_tab,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "CHANNEL_MESSAGE")?,
                        u.get(this, "blinkTab")?,
                    ],
                )?;
                u.send(
                    new_tab,
                    "addEventListener",
                    &[
                        u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                        u.get(this, "handleFocusOut")?,
                    ],
                )?;
                u.send(
                    u.class("scaleform.gfx.TextFieldEx")?,
                    "setVerticalAlign",
                    &[
                        u.path(new_tab, &["text_inpput", "textField"])?,
                        u.text("center"),
                    ],
                )?;
                u.send(
                    u.class("scaleform.gfx.TextFieldEx")?,
                    "setVerticalAlign",
                    &[
                        u.path(new_tab, &["labelTextField", "textField"])?,
                        u.text("center"),
                    ],
                )?;
                u.set(new_tab, "owner", this)?;
                u.send(new_tab, "setData", &[tab_data])?;
                u.set(
                    new_tab,
                    "name",
                    u.plus(u.text("tab_"), u.get(tab_data, "name")?),
                )?;
                u.set(new_tab, "send_function", u.get(this, "send_function")?)?;
                u.send(new_tab, "setStyleSheet", &[u.get(this, "_style")?])?;
                u.set(new_tab, "visible", Flag(false))?;
                u.put(u.get(this, "_tabs")?, u.get(tab_data, "id")?, new_tab)?;
                u.send(this, "checkStatusIcon", &[new_tab])?;
                u.send(
                    u.get(this, "parent")?,
                    "addChild",
                    &[u.at(u.get(this, "_tabs")?, u.get(tab_data, "id")?)?],
                )?;
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        Ok(Undefined)
    }

    fn blink_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let mut i: Value;
        let tab_data = u.send(
            u.cast(
                u.get(event, "target")?,
                u.class("survarium.chat.LobbyChatTab")?,
            ),
            "getData",
            &[],
        )?;
        if u.truth(tab_data) {
            i = Number(0.0);

            while u.compare(
                i,
                u.path(this, &["_tapPageRenderer", "dataProvider", "length"])?,
                Comparison::Less,
            ) {
                u.iteration()?;
                if (u.truth(u.at(u.path(this, &["_tapPageRenderer", "dataProvider"])?, i)?))
                    && (u.equals(
                        u.get(
                            u.at(u.path(this, &["_tapPageRenderer", "dataProvider"])?, i)?,
                            "id",
                        )?,
                        u.get(tab_data, "id")?,
                    ))
                {
                    u.set(
                        u.at(u.path(this, &["_tapPageRenderer", "dataProvider"])?, i)?,
                        "blink",
                        u.get(tab_data, "blink")?,
                    )?;
                    break;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
        }
        u.send(
            u.path(this, &["_tapPageRenderer", "dataProvider"])?,
            "invalidate",
            &[],
        )?;
        Ok(Undefined)
    }

    fn hide_tab(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.truth(u.path(this, &["stage", "focus"])?) {
            u.set(u.get(this, "stage")?, "focus", Null)?;
        }
        u.set(u.get(event, "target")?, "visible", Flag(false))?;
        u.send(this, "unfocusTab", &[])?;
        Ok(Undefined)
    }

    fn on_close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("hide_chat_button")],
        )?;
        u.set(this, "visible", Flag(false))?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CLOSE")?])?],
        )?;
        Ok(Undefined)
    }

    fn on_tx_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.set(this, "_lastIdx", u.get(event, "buttonIdx")?)?;
        Ok(Undefined)
    }

    fn click_link_handler_double(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn click_link_handler(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let line_index: Value;

        let mut is_friend: Value;
        let claim_options: Value;
        let mut menu_items = Null;
        let mut i: Value;
        let tab = u.cast(
            u.path(event, &["target", "parent", "parent"])?,
            u.class("survarium.chat.LobbyChatTab")?,
        );
        if (u.equals(u.get(this, "_activeTab")?, Number(-1.0)))
            || (!u.equals(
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
                u.get(u.send(tab, "getData", &[])?, "id")?,
            ))
        {
            u.send(
                this,
                "focusTab",
                &[u.get(u.send(tab, "getData", &[])?, "id")?],
            )?;
            line_index = Number(f64::from(u.int(u.send(
                u.path(tab, &["text_chat", "textField"])?,
                "getLineIndexAtPoint",
                &[
                    u.path(tab, &["text_chat", "textField", "mouseX"])?,
                    u.path(tab, &["text_chat", "textField", "mouseY"])?,
                ],
            )?)));
            if !u.equals(line_index, Number(-1.0)) {
                _ = u.coerce(
                    u.send(
                        u.path(tab, &["text_chat", "textField"])?,
                        "getLineText",
                        &[line_index],
                    )?,
                    Kind::String,
                );
            }
        }
        let colon = Number(f64::from(u.int(u.send(
            u.get(event, "text")?,
            "indexOf",
            &[u.text(":")],
        )?)));
        let link_kind = u.coerce(
            if u.compare(colon, Number(0.0), Comparison::Less) {
                u.get(event, "text")?
            } else {
                u.send(u.get(event, "text")?, "substring", &[Number(0.0), colon])?
            },
            Kind::String,
        );
        let link_name = u.coerce(
            if u.compare(colon, Number(0.0), Comparison::Less) {
                Null
            } else {
                u.send(
                    this,
                    "linkedName",
                    &[u.send(
                        u.get(event, "text")?,
                        "substring",
                        &[u.plus(colon, Number(1.0))],
                    )?],
                )?
            },
            Kind::String,
        );
        if ((u.equals(link_kind, u.text("name"))) && (!link_name.missing()))
            && (!u.equals(u.path(this, &["_data", "name"])?, link_name))
        {
            u.set(this, "_lastName", link_name)?;
            is_friend = Flag(false);
            if u.truth(u.get(this, "_friends")?) {
                i = Number(0.0);

                while u.compare(i, u.path(this, &["_friends", "length"])?, Comparison::Less) {
                    u.iteration()?;
                    if u.equals(
                        u.get(u.at(u.get(this, "_friends")?, i)?, "name")?,
                        u.get(this, "_lastName")?,
                    ) {
                        is_friend = Flag(true);
                        break;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                }
            }
            claim_options = u.list(&[]);
            if (u.equals(u.get(this, "_lastIdx")?, Number(1.0)))
                && (u.truth(u.get(this, "_lastName")?))
            {
                menu_items = u.list(&[]);
                if !(u.truth(is_friend)) {
                    u.send(
                        menu_items,
                        "push",
                        &[u.record(&[
                            (
                                "name",
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[u.text("add_to_friends")],
                                )?,
                            ),
                            ("click_function", u.get(this, "addToFriend")?),
                        ])],
                    )?;
                }
                u.send(
                    menu_items,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("add_to_ignore")],
                            )?,
                        ),
                        ("click_function", u.get(this, "addToIgnore")?),
                    ])],
                )?;
                if (!u.equals(u.get(this, "_activeTab")?, Number(-1.0)))
                    && (!u.equals(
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
                        Number(0.0),
                    ))
                {
                    u.send(
                        menu_items,
                        "push",
                        &[u.record(&[
                            (
                                "name",
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[u.text("send_message")],
                                )?,
                            ),
                            ("click_function", u.get(this, "privateMessage")?),
                        ])],
                    )?;
                }
                if ((u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "commander")?))
                    && (!(u
                        .truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isSquadFull")?))))
                    && (!(u.truth(u.send(
                        u.class("survarium.friends.SquadList")?,
                        "isInSquad",
                        &[u.get(this, "_lastName")?],
                    )?)))
                {
                    u.send(
                        menu_items,
                        "push",
                        &[u.record(&[
                            (
                                "name",
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[u.text("invite_to_squad")],
                                )?,
                            ),
                            ("click_function", u.get(this, "addToSquad")?),
                        ])],
                    )?;
                }
            } else if ((u.equals(u.get(this, "_lastIdx")?, Number(0.0)))
                && (u.truth(u.get(this, "_lastName")?)))
                && (!u.equals(u.get(this, "_activeTab")?, Number(-1.0)))
                && u.truth(tab)
            {
                u.send(
                    tab,
                    "srartMessage",
                    &[u.plus(u.get(this, "_lastName")?, u.text(", "))],
                )?;
            }
            if (u.truth(menu_items)) && (u.truth(u.get(menu_items, "length")?)) {
                u.send(
                    claim_options,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("bot_or_cheater_claim")],
                            )?,
                        ),
                        ("nickname", u.get(this, "_lastName")?),
                        ("click_function", u.get(this, "flagPlayer")?),
                        ("callBack", Flag(true)),
                        ("index", Number(1.0)),
                        ("subIndex", Number(1.0)),
                    ])],
                )?;
                u.send(
                    claim_options,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("swearing_claim")],
                            )?,
                        ),
                        ("nickname", u.get(this, "_lastName")?),
                        ("click_function", u.get(this, "flagPlayer")?),
                        ("callBack", Flag(true)),
                        ("index", Number(1.0)),
                        ("subIndex", Number(2.0)),
                    ])],
                )?;
                u.send(
                    claim_options,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("non_sport_behavior_claim")],
                            )?,
                        ),
                        ("nickname", u.get(this, "_lastName")?),
                        ("click_function", u.get(this, "flagPlayer")?),
                        ("callBack", Flag(true)),
                        ("index", Number(1.0)),
                        ("subIndex", Number(3.0)),
                    ])],
                )?;
                u.send(
                    claim_options,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("account_trading_claim")],
                            )?,
                        ),
                        ("nickname", u.get(this, "_lastName")?),
                        ("click_function", u.get(this, "flagPlayer")?),
                        ("callBack", Flag(true)),
                        ("index", Number(1.0)),
                        ("subIndex", Number(4.0)),
                    ])],
                )?;
                u.send(
                    menu_items,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("claim_player")],
                            )?,
                        ),
                        ("options", claim_options),
                    ])],
                )?;
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "show",
                    &[menu_items, Number(0.0), Number(0.0), this],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn flag_player(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let item = Value::arg(args, 0);
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("comment_about_user"),
                u.get(item, "nickname")?,
                u.get(item, "index")?,
                u.get(item, "subIndex")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn add_to_squad(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("invite_to_squad"), u.get(this, "_lastName")?],
        )?;
        Ok(Undefined)
    }

    fn add_to_friend(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("add_friend_name"), u.get(this, "_lastName")?],
        )?;
        Ok(Undefined)
    }

    fn add_to_ignore(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("add_ignore_name"), u.get(this, "_lastName")?],
        )?;
        Ok(Undefined)
    }

    fn private_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("start_friend_message"), u.get(this, "_lastName")?],
        )?;
        Ok(Undefined)
    }

    fn room_line(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let message = Value::arg(args, 0);
        if u.get(message, "color")?.missing() {
            u.set(message, "color", u.text("White"))?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "BEHIND", Number(1.0))?;
        u.set(this, "ON_TOP", Number(2.0))?;
        u.set(this, "CLEAR_IGNORE_CALLS", Number(12.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_def_tab_width", Number(550.0))?;
        u.set(this, "_def_tab_height", Number(510.0))?;
        u.set(this, "_start_tab_shiftX", Number(40.0))?;
        u.set(this, "_start_tab_shiftY", Number(70.0))?;
        u.set(this, "_min_tab_width", Number(350.0))?;
        u.set(this, "_min_tab_height", Number(210.0))?;
        u.set(this, "_max_tab_width", Number(900.0))?;
        u.set(this, "_max_tab_height", Number(570.0))?;
        u.set(this, "_def_font_size", Number(15.0))?;
        u.set(this, "_def_font_size_big", Number(19.0))?;
        u.set(this, "_fontScale", Number(1.207))?;
        u.set(this, "_last_index", Number(-1.0))?;
        u.set(this, "_selectedIndex", Number(-1.0))?;
        u.set(this, "_tabs", u.construct(u.class("Dictionary")?, &[])?)?;
        u.base_init(this, "survarium.chat.Chat", &[])?;
        u.set(this, "_activeTab", Number(-1.0))?;
        u.set(this, "_selectedIndex", Number(-1.0))?;
        Ok(Undefined)
    }
}

pub mod lobby_chat_tab {
    use super::*;
    pub const LOBBY_CHAT_TAB: Panel = Panel {
        name: "survarium.chat.LobbyChatTab",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("send_function", Kind::Reference),
            Field("text_inpput", Kind::Reference),
            Field("ignoreFocus", Kind::Boolean),
            Field("back", Kind::Reference),
            Field("text_chat", Kind::Reference),
            Field("labelTextField", Kind::Reference),
            Field("btn_close", Kind::Reference),
            Field("btn_hide", Kind::Reference),
            Field("dragger0", Kind::Reference),
            Field("dragger1", Kind::Reference),
            Field("dragger2", Kind::Reference),
            Field("dragger3", Kind::Reference),
            Field("enterArrow", Kind::Reference),
            Field("statusIndicator", Kind::Reference),
            Field("_minWidth", Kind::Int),
            Field("_minHeight", Kind::Int),
            Field("_maxWidth", Kind::Int),
            Field("_maxHeight", Kind::Int),
            Field("_myScaleFactor", Kind::Number),
            Field("_hasMoved", Kind::Boolean),
            Field("_isTyping", Kind::Boolean),
            Field("_nline", Kind::String),
            Field("_maxLines", Kind::Int),
            Field("_lastIdx", Kind::Int),
            Field("_pos", Kind::Int),
            Field("_was_last", Kind::Boolean),
            Field("_allowed_names", Kind::Reference),
            Field("_lastName", Kind::String),
            Field("_dragPoint", Kind::Reference),
            Field("_data", Kind::Reference),
            Field("_owner", Kind::Reference),
            Field("_started", Kind::Boolean),
            Write("owner", set_owner),
            Read("handled", get_handled),
            Write("x", set_x),
            Write("y", set_y),
            Write("width", set_width),
            Read("width", get_width),
            Write("height", set_height),
            Read("height", get_height),
            Method("setData", set_data),
            Method("getData", get_data),
            Method("focusTextInput", focus_text_input),
            Method("scrollToBottom", scroll_to_bottom),
            Method("srartMessage", srart_message),
            Method("setSizeLimits", set_size_limits),
            Method("submitText", submit_text),
            Method("setStyleSheet", set_style_sheet),
            Method("prepareToResize", prepare_to_resize),
            Method("clear", clear),
            Method("addMoveListeners", add_move_listeners),
            Method("removeMoveListeners", remove_move_listeners),
            Method("onMouseIN", on_mouse_in),
            Method("onMouseLeave", on_mouse_leave),
            Method("onMouseMove", on_mouse_move),
            Method("startResize", start_resize),
            Method("startMoveTop", start_move_top),
            Method("startMove", start_move),
            Method("stopMove", stop_move),
            Method("stopResize", stop_resize),
            Method("chMove", ch_move),
            Method("chResize", ch_resize),
            Method("checkLenght", check_lenght),
            Method("addMessage", add_message),
            Method("onClose", on_close),
            Method("onHide", on_hide),
            Method("checkChat", check_chat),
            Method("addToSquad", add_to_squad),
            Method("addToFriend", add_to_friend),
            Method("addToIgnore", add_to_ignore),
            Method("privateMessage", private_message),
            Method("configUI", config_ui),
            Method("handleFocusIn", handle_focus_in),
            Method("draw", draw),
            Method("onLocal", on_local),
            Method("moveCaret", move_caret),
            Method("onRenderFocus", on_render_focus),
            Method("onRender", on_render),
            Method("stop_enter_text", stop_enter_text),
            Method("start_enter_text", start_enter_text),
            Method("stop_enter_text_area", stop_enter_text_area),
            Method("start_enter_text_area", start_enter_text_area),
            Method("sendText", send_text),
            Method("onNewState", on_new_state),
            Method("checkInputKeyForSubmit", check_input_key_for_submit),
        ],
        start: None,
        create: Some(build),
    };

    fn set_owner(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_owner", value)?;
        Ok(Undefined)
    }

    fn get_handled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_hasMoved")?)))
    }

    fn set_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "x",
            Number(
                (f64::from(u.int(Number(
                    (u.number(value)) * (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
                )))) / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(
            this,
            "scaleform.clik.core.UIComponent",
            "y",
            Number(
                (f64::from(u.int(Number(
                    (u.number(value)) * (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
                )))) / (u.number(u.get(u.class("MainScene")?, "scaleFactor")?)),
            ),
        )?;
        Ok(Undefined)
    }

    fn set_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(
            u.get(this, "text_inpput")?,
            "setSize",
            &[
                Number(
                    ((u.number(value)) - (8.0)) - (u.number(u.path(this, &["text_inpput", "x"])?)),
                ),
                u.path(this, &["text_inpput", "height"])?,
            ],
        )?;
        u.set(u.get(this, "back")?, "width", value)?;
        u.set(
            u.get(this, "btn_close")?,
            "x",
            Number(
                ((u.number(value)) - (u.number(u.path(this, &["btn_close", "width"])?))) - (5.0),
            ),
        )?;
        u.set(
            u.get(this, "btn_hide")?,
            "x",
            Number(
                ((u.number(if u.truth(u.path(this, &["btn_close", "visible"])?) {
                    u.path(this, &["btn_close", "x"])?
                } else {
                    value
                })) - (u.number(u.path(this, &["btn_hide", "width"])?)))
                    - (5.0),
            ),
        )?;
        u.send(
            u.get(this, "text_chat")?,
            "setSize",
            &[
                Number((u.number(value)) - (13.0)),
                u.path(this, &["text_chat", "height"])?,
            ],
        )?;
        u.set(
            u.get(this, "dragger1")?,
            "x",
            u.set(
                u.get(this, "dragger3")?,
                "x",
                Number((u.number(value)) - (20.0)),
            )?,
        )?;
        u.set(
            u.get(this, "enterArrow")?,
            "x",
            Number((u.number(value)) - (40.0)),
        )?;
        u.set(u.get(this, "labelTextField")?, "x", Number(51.0))?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["back", "width"])?)))
    }

    fn set_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut value = Number(u.number(Value::arg(args, 0)));
        if u.compare(value, u.get(this, "_minHeight")?, Comparison::Less) {
            value = Number(u.number(u.get(this, "_minHeight")?));
        }
        u.set(u.get(this, "back")?, "height", value)?;
        u.set(
            u.get(this, "text_inpput")?,
            "y",
            Number((u.number(value)) - (38.0)),
        )?;
        u.send(
            u.get(this, "text_chat")?,
            "setSize",
            &[
                u.path(this, &["text_chat", "width"])?,
                Number((u.number(value)) - (105.0)),
            ],
        )?;
        u.set(
            u.get(this, "dragger2")?,
            "y",
            u.set(
                u.get(this, "dragger3")?,
                "y",
                Number((u.number(value)) - (20.0)),
            )?,
        )?;
        u.set(
            u.get(this, "enterArrow")?,
            "y",
            Number((u.number(value)) - (28.0)),
        )?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.path(this, &["back", "height"])?)))
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let tab_data = Value::arg(args, 0);
        u.set(this, "_data", tab_data)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn focus_text_input(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "text_inpput")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRenderFocus")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn scroll_to_bottom(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "text_chat")?,
            "position",
            u.path(this, &["text_chat", "textField", "maxScrollV"])?,
        )?;
        Ok(Undefined)
    }

    fn srart_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message_text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "text_inpput")?, "text", message_text)?;
        u.send(
            u.get(this, "text_inpput")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn set_size_limits(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_min_width = Number(f64::from(u.int(Value::arg(args, 0))));
        let new_min_height = Number(f64::from(u.int(Value::arg(args, 1))));
        let new_max_width = Number(f64::from(u.int(Value::arg(args, 2))));
        let new_max_height = Number(f64::from(u.int(Value::arg(args, 3))));
        u.set(this, "_minWidth", new_min_width)?;
        u.set(this, "_minHeight", new_min_height)?;
        u.set(this, "_maxWidth", new_max_width)?;
        u.set(this, "_maxHeight", new_max_height)?;
        Ok(Undefined)
    }

    fn submit_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.path(this, &["text_inpput", "text"])?, u.text("")) {
            return Ok(Undefined);
        }
        let is_sent = Flag(u.truth(u.send(this, "sendText", &[])?));
        if u.truth(is_sent) {
            u.set(u.get(this, "text_inpput")?, "text", u.text(""))?;
            u.set(
                u.path(this, &["text_inpput", "textField"])?,
                "text",
                u.text(""),
            )?;
        }
        Ok(Undefined)
    }

    fn set_style_sheet(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let style_sheet = Value::arg(args, 0);
        u.set(
            u.path(this, &["text_chat", "textField"])?,
            "styleSheet",
            style_sheet,
        )?;
        Ok(Undefined)
    }

    fn prepare_to_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_pos", u.path(this, &["text_chat", "position"])?)?;
        u.set(
            this,
            "_was_last",
            Flag(u.equals(
                u.path(this, &["text_chat", "position"])?,
                u.path(this, &["text_chat", "textField", "maxScrollV"])?,
            )),
        )?;
        u.send(
            u.get(this, "text_chat")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "checkChat")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn clear(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_data", Null)?;
        u.send(
            u.get(this, "btn_close")?,
            "removeEventListener",
            &[u.text("buttonClick"), u.get(this, "onClose")?],
        )?;
        u.send(
            u.get(this, "btn_hide")?,
            "removeEventListener",
            &[u.text("buttonClick"), u.get(this, "onHide")?],
        )?;
        u.send(
            u.get(this, "text_inpput")?,
            "removeEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_UP")?,
                u.get(this, "checkInputKeyForSubmit")?,
            ],
        )?;
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "removeEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "stop_enter_text")?,
            ],
        )?;
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "removeEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "start_enter_text")?,
            ],
        )?;
        u.send(
            u.path(this, &["text_chat", "textField"])?,
            "removeEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "stop_enter_text_area")?,
            ],
        )?;
        u.send(
            u.path(this, &["text_chat", "textField"])?,
            "removeEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "start_enter_text_area")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger2")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startResize")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger3")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startResize")?,
            ],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "onMouseLeave")?,
            ],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "onMouseIN")?,
            ],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "onMouseMove")?,
            ],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "handleFocusIn")?,
            ],
        )?;
        u.send(
            u.get(this, "back")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startMoveTop")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger0")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startMove")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger1")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startMove")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn add_move_listeners(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.send(
            this,
            "hasEventListener",
            &[u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?],
        )?)) {
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                    u.get(this, "onMouseMove")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn remove_move_listeners(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "onMouseMove")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_mouse_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(this, "addMoveListeners", &[])?;
        u.send(this, "onMouseMove", &[event])?;
        Ok(Undefined)
    }

    fn on_mouse_leave(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(this, "removeMoveListeners", &[])?;
        if !u.equals(u.get(event, "target")?, u.get(this, "back")?) {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("set_mouse_cursor"), Number(1.0)],
            )?;
        }
        Ok(Undefined)
    }

    fn on_mouse_move(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (u.compare(u.get(this, "mouseY")?, Number(50.0), Comparison::Less))
            && (((u.get(event, "target")? == u.get(this, "back")?)
                || (u.get(event, "target")? == u.get(this, "dragger0")?))
                || (u.get(event, "target")? == u.get(this, "dragger1")?))
        {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("set_mouse_cursor"), Number(7.0)],
            )?;
        } else if u.get(event, "target")? == u.get(this, "dragger2")? {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("set_mouse_cursor"), Number(8.0)],
            )?;
        } else if u.get(event, "target")? == u.get(this, "dragger3")? {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("set_mouse_cursor"), Number(9.0)],
            )?;
        } else if (!(u.is(u.get(event, "target")?, u.class("TextField")?)))
            || ((u.is(u.get(event, "target")?, u.class("TextField")?))
                && (u.equals(
                    u.get(
                        u.cast(u.get(event, "target")?, u.class("TextField")?),
                        "selectable",
                    )?,
                    Flag(false),
                )))
        {
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("set_mouse_cursor"), Number(1.0)],
            )?;
        }
        Ok(Undefined)
    }

    fn start_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_dragPoint",
            u.construct(
                u.class("Point")?,
                &[u.get(this, "mouseX")?, u.get(this, "mouseY")?],
            )?,
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "chResize")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "stopResize")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn start_move_top(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.compare(u.get(this, "mouseY")?, Number(50.0), Comparison::Less) {
            u.send(this, "startMove", &[event])?;
        }
        Ok(Undefined)
    }

    fn start_move(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_dragPoint",
            u.construct(
                u.class("Point")?,
                &[u.get(this, "mouseX")?, u.get(this, "mouseY")?],
            )?,
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "chMove")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "stopMove")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn stop_move(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "chMove")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "stopMove")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn stop_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(this, "chResize")?,
            ],
        )?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "stopResize")?,
            ],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("set_mouse_cursor"), Number(1.0)],
        )?;
        Ok(Undefined)
    }

    fn ch_move(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut dx = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["_dragPoint", "x"])?)) - (u.number(u.get(this, "mouseX")?)),
        ))));
        let mut dy = Number(f64::from(u.int(Number(
            (u.number(u.path(this, &["_dragPoint", "y"])?)) - (u.number(u.get(this, "mouseY")?)),
        ))));
        if u.compare(
            Number((u.number(u.get(this, "y")?)) - (u.number(dy))),
            Number(0.0),
            Comparison::Less,
        ) {
            dy = Number(f64::from(u.int(u.get(this, "y")?)));
        }
        if u.compare(
            u.plus(
                Number((u.number(u.get(this, "y")?)) - (u.number(dy))),
                Number(
                    (u.number(u.get(this, "height")?)) / (u.number(u.get(this, "_myScaleFactor")?)),
                ),
            ),
            u.get(u.class("MainScene")?, "stageHeight")?,
            Comparison::Greater,
        ) {
            dy = Number(f64::from(u.int(Number(
                -((u.number(u.get(u.class("MainScene")?, "stageHeight")?))
                    - (u.number(u.plus(
                        u.get(this, "y")?,
                        Number(
                            (u.number(u.get(this, "height")?))
                                / (u.number(u.get(this, "_myScaleFactor")?)),
                        ),
                    )))),
            ))));
        }
        if u.compare(
            Number((u.number(u.get(this, "x")?)) - (u.number(dx))),
            Number(0.0),
            Comparison::Less,
        ) {
            dx = Number(f64::from(u.int(u.get(this, "x")?)));
        }
        if u.compare(
            u.plus(
                Number((u.number(u.get(this, "x")?)) - (u.number(dx))),
                Number(
                    (u.number(u.get(this, "width")?)) / (u.number(u.get(this, "_myScaleFactor")?)),
                ),
            ),
            u.get(u.class("MainScene")?, "stageWidth")?,
            Comparison::Greater,
        ) {
            dx = Number(f64::from(u.int(Number(
                -((u.number(u.get(u.class("MainScene")?, "stageWidth")?))
                    - (u.number(u.plus(
                        u.get(this, "x")?,
                        Number(
                            (u.number(u.get(this, "width")?))
                                / (u.number(u.get(this, "_myScaleFactor")?)),
                        ),
                    )))),
            ))));
        }
        u.set(
            this,
            "x",
            Number((u.number(u.get(this, "x")?)) - (u.number(dx))),
        )?;
        u.set(
            this,
            "y",
            Number((u.number(u.get(this, "y")?)) - (u.number(dy))),
        )?;
        u.set(this, "_hasMoved", Flag(true))?;
        Ok(Undefined)
    }

    fn ch_resize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let dw: Value;

        let old_x: Value;
        if u.compare(
            u.path(this, &["_dragPoint", "x"])?,
            Number(80.0),
            Comparison::Less,
        ) {
            dw = Number(u.number(u.send(
                u.class("Math")?,
                "min",
                &[
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(
                                (u.number(u.path(this, &["_dragPoint", "x"])?))
                                    - (u.number(u.get(this, "mouseX")?)),
                            ),
                            Number(
                                (u.number(u.get(this, "_minWidth")?))
                                    - (u.number(u.get(this, "width")?)),
                            ),
                        ],
                    )?,
                    Number(
                        (u.number(u.get(this, "_maxWidth")?)) - (u.number(u.get(this, "width")?)),
                    ),
                ],
            )?));
            old_x = Number(u.number(u.get(this, "x")?));
            u.set(
                this,
                "x",
                Number(
                    (u.number(u.get(this, "x")?))
                        - ((u.number(dw)) / (u.number(u.get(this, "_myScaleFactor")?))),
                ),
            )?;
            u.set(
                this,
                "width",
                u.plus(
                    u.get(this, "width")?,
                    Number((u.number(old_x)) - (u.number(u.get(this, "x")?))),
                ),
            )?;
        } else {
            dw = Number(u.number(u.send(
                u.class("Math")?,
                "min",
                &[
                    u.send(
                        u.class("Math")?,
                        "max",
                        &[
                            Number(
                                (u.number(u.get(this, "mouseX")?))
                                    - (u.number(u.path(this, &["_dragPoint", "x"])?)),
                            ),
                            Number(
                                (u.number(u.get(this, "_minWidth")?))
                                    - (u.number(u.get(this, "width")?)),
                            ),
                        ],
                    )?,
                    Number(
                        (u.number(u.get(this, "_maxWidth")?)) - (u.number(u.get(this, "width")?)),
                    ),
                ],
            )?));
            {
                let target_obj = u.get(this, "_dragPoint")?;
                u.set(target_obj, "x", u.plus(u.get(target_obj, "x")?, dw))?
            };
            u.set(this, "width", u.plus(u.get(this, "width")?, dw))?;
        }
        let dh = Number(u.number(u.send(
            u.class("Math")?,
            "min",
            &[
                u.send(
                    u.class("Math")?,
                    "max",
                    &[
                        Number(
                            (u.number(u.get(this, "mouseY")?))
                                - (u.number(u.path(this, &["_dragPoint", "y"])?)),
                        ),
                        Number(
                            (u.number(u.get(this, "_minHeight")?))
                                - (u.number(u.path(this, &["back", "height"])?)),
                        ),
                    ],
                )?,
                Number(
                    (u.number(u.get(this, "_maxHeight")?))
                        - (u.number(u.path(this, &["back", "height"])?)),
                ),
            ],
        )?));
        {
            let target_obj = u.get(this, "_dragPoint")?;
            u.set(target_obj, "y", u.plus(u.get(target_obj, "y")?, dh))?
        };
        u.set(
            this,
            "height",
            u.plus(u.path(this, &["back", "height"])?, dh),
        )?;
        Ok(Undefined)
    }

    fn check_lenght(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let max_lines = Number(f64::from(u.int(Value::arg(args, 0))));

        let mut cut_pos: Value;
        let mut i: Value;
        let chat_field = u.path(this, &["text_chat", "textField"])?;
        if u.compare(
            u.get(chat_field, "numLines")?,
            max_lines,
            Comparison::Greater,
        ) {
            cut_pos = Number(f64::from(u.int(Number(-1.0))));
            i = Number(0.0);

            while u.compare(
                i,
                Number((u.number(u.get(chat_field, "numLines")?)) - (u.number(max_lines))),
                Comparison::Less,
            ) {
                u.iteration()?;
                cut_pos = Number(f64::from(u.int(u.send(
                    u.get(chat_field, "htmlText")?,
                    "indexOf",
                    &[u.text("\x0a"), u.plus(cut_pos, Number(1.0))],
                )?)));
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
            }
            u.set(
                u.get(this, "text_chat")?,
                "htmlText",
                u.send(
                    u.get(chat_field, "htmlText")?,
                    "substring",
                    &[
                        u.plus(cut_pos, Number(1.0)),
                        u.path(chat_field, &["htmlText", "length"])?,
                    ],
                )?,
            )?;
            u.send(u.get(this, "text_chat")?, "validateNow", &[])?;
        }
        Ok(Undefined)
    }

    fn add_message(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let message_text = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_pos", u.path(this, &["text_chat", "position"])?)?;
        u.set(
            this,
            "_was_last",
            Flag(u.equals(
                u.path(this, &["text_chat", "position"])?,
                u.path(this, &["text_chat", "textField", "maxScrollV"])?,
            )),
        )?;
        u.send(
            u.get(this, "text_chat")?,
            "appendHtml",
            &[u.plus(message_text, u.get(this, "_nline")?)],
        )?;
        u.send(u.get(this, "text_chat")?, "validateNow", &[])?;
        u.send(
            u.get(this, "text_chat")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "checkChat")?,
            ],
        )?;
        if !(u.truth(u.get(this, "visible")?)) {
            if u.truth(u.get(this, "_data")?) {
                u.set(u.get(this, "_data")?, "blink", Flag(true))?;
            }
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(
                    u.class("Event")?,
                    &[u.get(u.class("Event")?, "CHANNEL_MESSAGE")?],
                )?],
            )?;
        }
        Ok(Undefined)
    }

    fn on_close(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "stage")?) {
            u.set(u.get(this, "stage")?, "focus", Null)?;
        }
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("chat_tab_close"), u.path(this, &["_data", "id"])?],
        )?;
        Ok(Undefined)
    }

    fn on_hide(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CLOSE")?])?],
        )?;
        Ok(Undefined)
    }

    fn check_chat(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let _ = Value::arg(args, 0);
        u.send(
            u.get(this, "text_chat")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "checkChat")?,
            ],
        )?;
        u.send(this, "checkLenght", &[u.get(this, "_maxLines")?])?;
        if !(u.truth(u.get(this, "_was_last")?)) {
            u.set(u.get(this, "text_chat")?, "position", u.get(this, "_pos")?)?;
        } else {
            u.set(
                u.get(this, "text_chat")?,
                "position",
                u.path(this, &["text_chat", "textField", "maxScrollV"])?,
            )?;
        }
        Ok(Undefined)
    }

    fn add_to_squad(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("invite_to_squad"), u.get(this, "_lastName")?],
        )?;
        Ok(Undefined)
    }

    fn add_to_friend(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("add_friend_name"), u.get(this, "_lastName")?],
        )?;
        Ok(Undefined)
    }

    fn add_to_ignore(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("add_ignore_name"), u.get(this, "_lastName")?],
        )?;
        Ok(Undefined)
    }

    fn private_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("start_friend_message"), u.get(this, "_lastName")?],
        )?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(this, "focusable", Flag(true))?;
        u.set(u.get(this, "back")?, "focusTarget", this)?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[u.get(this, "onLocal")?, u.text("enter_chat_message")],
        )?;
        u.set(this, "layoutData", Null)?;
        if u.truth(u.get(this, "labelTextField")?) {
            u.set(u.get(this, "labelTextField")?, "mouseEnabled", Flag(false))?;
        }
        if u.truth(u.get(this, "labelTextField")?) {
            u.set(u.get(this, "labelTextField")?, "mouseChildren", Flag(false))?;
        }
        u.send(
            u.get(this, "back")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startMoveTop")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger0")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startMove")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger1")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startMove")?,
            ],
        )?;
        u.send(
            u.get(this, "btn_close")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onClose")?],
        )?;
        u.send(
            u.get(this, "btn_hide")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onHide")?],
        )?;
        let input_format = u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "getTextFormat",
            &[],
        )?;
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "setTextFormat",
            &[input_format],
        )?;
        u.set(
            u.path(this, &["text_inpput", "textField"])?,
            "defaultTextFormat",
            input_format,
        )?;
        u.set(
            u.get(this, "text_inpput")?,
            "defaultTextFormat",
            input_format,
        )?;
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
        u.send(
            u.path(this, &["text_chat", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "stop_enter_text_area")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.path(this, &["text_chat", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "start_enter_text_area")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "back")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startMoveTop")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger0")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startMove")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger1")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startMove")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger2")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startResize")?,
            ],
        )?;
        u.send(
            u.get(this, "dragger3")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                u.get(this, "startResize")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "onMouseLeave")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OVER")?,
                u.get(this, "onMouseIN")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "handleFocusIn")?,
            ],
        )?;
        u.set(u.get(this, "btn_hide")?, "visible", Flag(true))?;
        u.set(u.get(this, "btn_hide")?, "enabled", Flag(true))?;
        u.set(
            u.get(this, "dragger0")?,
            "scaleX",
            u.set(
                u.get(this, "dragger1")?,
                "scaleX",
                u.set(
                    u.get(this, "dragger0")?,
                    "scaleY",
                    u.set(u.get(this, "dragger1")?, "scaleY", Number(0.5))?,
                )?,
            )?,
        )?;
        u.set(u.get(this, "dragger1")?, "y", Number(-6.0))?;
        u.send(
            u.get(this, "enterArrow")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "submitText")?,
            ],
        )?;
        u.set(u.get(this, "enterArrow")?, "alpha", Number(0.3))?;
        u.set(u.get(this, "text_chat")?, "selectable", Flag(true))?;
        Ok(Undefined)
    }

    fn handle_focus_in(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(event, "stopImmediatePropagation", &[])?;
        u.send(
            u.get(this, "_owner")?,
            "focusTab",
            &[u.path(this, &["_data", "id"])?],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("size")])?) {
            u.send(u.get(this, "text_chat")?, "invalidate", &[u.text("size")])?;
            u.send(u.get(this, "text_chat")?, "invalidate", &[u.text("state")])?;
        }
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            if u.truth(u.get(this, "labelTextField")?) {
                u.set(
                    u.get(this, "labelTextField")?,
                    "text",
                    u.path(this, &["_data", "name"])?,
                )?;
                u.send(u.get(this, "labelTextField")?, "validateNow", &[])?;
            }
            u.set(
                u.get(this, "labelTextField")?,
                "x",
                if u.truth(u.path(this, &["statusIndicator", "visible"])?) {
                    Number(51.0)
                } else {
                    Number(34.0)
                },
            )?;
            u.set(
                u.get(this, "btn_close")?,
                "enabled",
                u.path(this, &["_data", "closable"])?,
            )?;
            u.set(
                u.get(this, "btn_close")?,
                "visible",
                u.path(this, &["_data", "closable"])?,
            )?;
            u.set(
                u.get(this, "btn_hide")?,
                "x",
                Number(
                    ((u.number(if u.truth(u.path(this, &["btn_close", "visible"])?) {
                        u.path(this, &["btn_close", "x"])?
                    } else {
                        u.get(this, "width")?
                    })) - (u.number(u.path(this, &["btn_hide", "width"])?)))
                        - (5.0),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn on_local(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(u.get(this, "text_inpput")?, "defaultText", value)?;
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

    fn on_render_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "text_inpput")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRenderFocus")?,
            ],
        )?;
        if !(u.truth(u.get(this, "visible")?)) {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "stage")?,
            "focus",
            u.path(this, &["text_inpput", "textField"])?,
        )?;
        u.set(u.get(this, "text_inpput")?, "text", u.text(""))?;
        Ok(Undefined)
    }

    fn on_render(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "stage")?, "focus", u.get(this, "text_inpput")?)?;
        u.send(this, "moveCaret", &[])?;
        u.send(
            u.get(this, "text_inpput")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "onRender")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn stop_enter_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);
        if (((!u.get(event, "relatedObject")?.missing())
            && (!u.equals(u.get(event, "relatedObject")?, u.get(this, "text_inpput")?)))
            && (!(u.truth(u.get(this, "ignoreFocus")?))))
            || ((u.truth(u.get(this, "_isTyping")?)) && (!(u.truth(u.get(this, "ignoreFocus")?))))
        {
            if !(u.truth(u.get(this, "_started")?)) {
            } else {
                u.set(this, "_started", Flag(false))?;
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("chat_enter_cancel")],
                )?;
                u.set(u.get(this, "enterArrow")?, "alpha", Number(0.3))?;
            }
            u.set(this, "_isTyping", Flag(false))?;
        }
        u.set(this, "ignoreFocus", Flag(false))?;
        Ok(Undefined)
    }

    fn start_enter_text(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);
        if (!u.get(event, "relatedObject")?.missing()) && (!(u.truth(u.get(this, "ignoreFocus")?)))
        {
            if u.truth(u.get(this, "_started")?) {
            } else {
                u.set(this, "_started", Flag(true))?;
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("chat_enter_start")],
                )?;
                u.set(u.get(this, "enterArrow")?, "alpha", Number(1.0))?;
            }
        }
        u.set(this, "ignoreFocus", Flag(false))?;
        u.set(this, "_isTyping", Flag(true))?;
        u.send(
            u.get(this, "text_inpput")?,
            "addEventListener",
            &[u.text("stateChange"), u.get(this, "onNewState")?],
        )?;
        Ok(Undefined)
    }

    fn stop_enter_text_area(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);
        if (((!u.get(event, "relatedObject")?.missing())
            && (!u.equals(u.get(event, "relatedObject")?, u.get(this, "text_chat")?)))
            && (!(u.truth(u.get(this, "ignoreFocus")?))))
            || ((u.truth(u.get(this, "_isTyping")?)) && (!(u.truth(u.get(this, "ignoreFocus")?))))
        {
            if !(u.truth(u.get(this, "_started")?)) {
            } else {
                u.set(this, "_started", Flag(false))?;
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("chat_enter_cancel")],
                )?;
            }
            u.set(this, "_isTyping", Flag(false))?;
        }
        u.set(this, "ignoreFocus", Flag(false))?;
        Ok(Undefined)
    }

    fn start_enter_text_area(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);
        if (!u.get(event, "relatedObject")?.missing()) && (!(u.truth(u.get(this, "ignoreFocus")?)))
        {
            if u.truth(u.get(this, "_started")?) {
            } else {
                u.set(this, "_started", Flag(true))?;
                u.send(
                    u.class("ExternalInterface")?,
                    "call",
                    &[u.text("chat_enter_start")],
                )?;
            }
        }
        u.set(this, "ignoreFocus", Flag(false))?;
        u.set(this, "_isTyping", Flag(true))?;
        Ok(Undefined)
    }

    fn send_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let is_valid: Value;
        let channel = Number(f64::from(
            u.int(u.path(this, &["_data", "channel_to_send"])?),
        ));
        if u.is(
            u.path(this, &["_owner", "send_function"])?,
            u.class("Function")?,
        ) {
            is_valid = u.send(
                u.get(this, "_owner")?,
                "send_function",
                &[u.get(this, "text_inpput")?, channel],
            )?;
            return Ok(Flag(u.truth(is_valid)));
        }
        Ok(Flag(false))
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

    fn check_input_key_for_submit(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(u.get(event, "keyCode")?, Number(150.0)) {
            u.send(this, "submitText", &[])?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_minWidth", Number(350.0))?;
        u.set(this, "_minHeight", Number(210.0))?;
        u.set(this, "_maxWidth", Number(650.0))?;
        u.set(this, "_maxHeight", Number(569.0))?;
        u.set(this, "_myScaleFactor", Number(1.0))?;
        u.set(this, "_nline", u.text("\x0a"))?;
        u.set(this, "_maxLines", Number(180.0))?;
        u.set(this, "_pos", Number(1.0))?;
        u.set(
            this,
            "_allowed_names",
            u.construct(u.class("Dictionary")?, &[])?,
        )?;
        u.set(this, "_dragPoint", u.construct(u.class("Point")?, &[])?)?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(u.get(this, "statusIndicator")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "statusIndicator")?,
            "tooltipRendererName",
            u.text("SrvProfileTipRenderer"),
        )?;
        u.send(
            u.get(this, "statusIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        Ok(Undefined)
    }
}
