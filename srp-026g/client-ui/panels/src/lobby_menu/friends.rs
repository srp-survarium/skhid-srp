use super::*;

pub mod chat_mute {
    use super::*;
    pub const CHAT_MUTE: Panel = Panel {
        name: "survarium.friends.ChatMute",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("ACTION", Kind::Uint),
            Field("OFF", Kind::Uint),
            Field("HIDDEN", Kind::Uint),
            Field("PLACEHOLDER", Kind::Uint),
            Field("SHOWN_MUTED", Kind::Uint),
            Field("CHOICES", Kind::Reference),
            Method("modeOf", mode_of),
            Method("options", options),
            Method("option", option),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn mode_of(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let nickname = u.coerce(Value::arg(args, 0), Kind::String);

        let listed = u.send(
            u.class("survarium.friends.FriendsMenu")?,
            "getIgnoredPlayer",
            &[nickname],
        )?;
        if listed.missing() {
            return Ok(Number(f64::from(u.int(u.get(this, "OFF")?) as u32)));
        }
        Ok(Number(f64::from(u.int(
            if !u.equals(
                Number(f64::from(
                    u.int(Number(f64::from(u.int(u.get(listed, "id")?) as u32)))
                        & u.int(u.get(this, "SHOWN_MUTED")?),
                )),
                Number(0.0),
            ) {
                u.get(this, "PLACEHOLDER")?
            } else {
                u.get(this, "HIDDEN")?
            },
        ) as u32)))
    }

    fn options(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let nickname = u.coerce(Value::arg(args, 0), Kind::String);

        let mut choice0: Value;
        let now = Number(f64::from(u.int(u.send(this, "modeOf", &[nickname])?) as u32));
        let out = u.list(&[]);
        {
            let iteration_values = u.get(this, "CHOICES")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                choice0 = u.at(iteration_values, key_of)?;
                if !u.equals(u.get(choice0, "mode")?, now) {
                    u.send(
                        out,
                        "push",
                        &[u.send(
                            this,
                            "option",
                            &[nickname, u.get(choice0, "mode")?, u.get(choice0, "key")?],
                        )?],
                    )?;
                }
            }
        }
        Ok(out)
    }

    fn option_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("comment_about_user"),
                u.get(outer, "nickname")?,
                u.get(u.class("survarium.friends.ChatMute")?, "ACTION")?,
                u.get(outer, "mode")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn option(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[
            ("$this", this),
            ("nickname", u.coerce(Value::arg(args, 0), Kind::String)),
            ("mode", Number(f64::from(u.int(Value::arg(args, 1)) as u32))),
        ]);
        let key = u.coerce(Value::arg(args, 2), Kind::String);
        Ok(u.record(&[
            (
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[key],
                )?,
            ),
            ("click_function", u.bind(scope, option_callback)),
        ]))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "ACTION", Number(254.0))?;
        u.set(this, "HIDDEN", Number(1.0))?;
        u.set(this, "PLACEHOLDER", Number(2.0))?;
        u.set(this, "SHOWN_MUTED", Number(2147483648.0))?;
        u.set(
            this,
            "CHOICES",
            u.list(&[
                u.record(&[
                    ("mode", u.get(this, "HIDDEN")?),
                    ("key", u.text("st_srp_hud_mute_hide")),
                ]),
                u.record(&[
                    ("mode", u.get(this, "PLACEHOLDER")?),
                    ("key", u.text("st_srp_hud_mute_mask")),
                ]),
                u.record(&[
                    ("mode", u.get(this, "OFF")?),
                    ("key", u.text("st_srp_hud_unmute")),
                ]),
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod friend_list_render {
    use super::*;
    pub const FRIEND_LIST_RENDER: Panel = Panel {
        name: "survarium.friends.FriendListRender",
        base: "survarium.controls.ListItemBase",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("status_tx", Kind::Reference),
            Field("titul_tx", Kind::Reference),
            Field("name_tx", Kind::Reference),
            Field("menuButton", Kind::Reference),
            Field("btn_ignore", Kind::Reference),
            Field("btn_acccept", Kind::Reference),
            Field("btn_cancel", Kind::Reference),
            Field("background", Kind::Reference),
            Field("status_indicator", Kind::Reference),
            Field("separator", Kind::Reference),
            Field("_roomItems", Kind::Reference),
            Field("_roomFriend", Kind::Number),
            Field("_roomAskedAt", Kind::Int),
            Field("_friendRoom", Kind::Reference),
            Method("removeFriend", remove_friend),
            Write("selected", set_selected),
            Write("highlighted", set_highlighted),
            Method("handleCrossClick", handle_cross_click),
            Method("addToFriends", add_to_friends),
            Method("removeIgnored", remove_ignored),
            Method("addToIgnore", add_to_ignore),
            Method("askToJoin", ask_to_join),
            Method("askToJoinSquad", ask_to_join_squad),
            Method("sendMessage", send_message),
            Read("height", get_height),
            Method("setState", set_state),
            Method("updateText", update_text),
            Method("configUI", config_ui),
            Method("showContextMenu", show_context_menu),
            Method("askToJoinClan", ask_to_join_clan),
            Method("flagPlayer", flag_player),
            Method("handleButtonClick", handle_button_click),
            Method("deselect", deselect),
            Method("onClick", on_click),
            Method("askFriendRoom", ask_friend_room),
            Method("takeFriendRooms", take_friend_rooms),
            Method("joinFriendRoom", join_friend_room),
        ],
        start: None,
        create: Some(build),
    };

    fn remove_friend(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("remove_friend"), u.path(this, &["data", "id"])?],
        )?;
        Ok(Undefined)
    }

    fn set_selected(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn set_highlighted(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "survarium.controls.ListItemBase", "selected", value)?;
        Ok(Undefined)
    }

    fn handle_cross_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.path(this, &["data", "ignored"])?) {
            u.send(this, "removeIgnored", &[])?;
        } else {
            u.send(this, "removeFriend", &[])?;
        }
        Ok(Undefined)
    }

    fn add_to_friends(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("add_friend"), u.path(this, &["data", "id"])?],
        )?;
        Ok(Undefined)
    }

    fn remove_ignored(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("remove_ignored"), u.path(this, &["data", "id"])?],
        )?;
        Ok(Undefined)
    }

    fn add_to_ignore(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("add_ignore"), u.path(this, &["data", "id"])?],
        )?;
        Ok(Undefined)
    }

    fn ask_to_join(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("ask_join_game"), u.path(this, &["data", "id"])?],
        )?;
        Ok(Undefined)
    }

    fn ask_to_join_squad(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("invite_to_squad"), u.path(this, &["data", "name"])?],
        )?;
        Ok(Undefined)
    }

    fn send_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let player_name = u.coerce(u.path(this, &["data", "name"])?, Kind::String);
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("start_friend_message"), player_name],
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("Event")?, "CONNECT")?, Flag(true)],
            )?],
        )?;
        Ok(Undefined)
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!(u.truth(u.get(this, "_data")?))) || (u.path(this, &["_data", "request"])?.missing()) {
            return Ok(Number(27.0));
        }
        Ok(Number(54.0))
    }

    fn set_state(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_state = u.coerce(Value::arg(args, 0), Kind::String);
        if (u.truth(u.get(this, "_data")?)) && (u.truth(u.path(this, &["_data", "isSeparator"])?)) {
            return Ok(Undefined);
        }
        u.base_send(
            this,
            "survarium.controls.ListItemBase",
            "setState",
            &[new_state],
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut can_answer: Value;
        if !(u.truth(u.get(this, "data")?)) {
            u.set(this, "visible", Flag(false))?;
            return Ok(Undefined);
        }
        u.set(this, "visible", Flag(true))?;
        let separator_row = Flag(u.truth(u.path(this, &["_data", "isSeparator"])?));
        u.set(u.get(this, "separator")?, "visible", separator_row)?;
        u.set(
            u.get(this, "status_indicator")?,
            "visible",
            u.set(
                u.get(this, "status_tx")?,
                "visible",
                u.set(
                    u.get(this, "name_tx")?,
                    "visible",
                    Flag(!(u.truth(u.path(this, &["separator", "visible"])?))),
                )?,
            )?,
        )?;
        if u.truth(separator_row) {
            u.set(
                u.path(this, &["separator", "textField"])?,
                "text",
                u.path(this, &["_data", "status_text"])?,
            )?;
            u.set(u.get(this, "menuButton")?, "visible", Flag(false))?;
        } else {
            u.set(u.get(this, "menuButton")?, "visible", Flag(true))?;
        }
        u.set(
            u.get(this, "name_tx")?,
            "text",
            if u.truth(u.path(this, &["data", "abbr"])?) {
                u.add(&[
                    u.text("["),
                    u.path(this, &["data", "abbr"])?,
                    u.text("] "),
                    u.path(this, &["data", "name"])?,
                ])
            } else {
                u.path(this, &["data", "name"])?
            },
        )?;
        u.send(u.get(this, "name_tx")?, "validateNow", &[])?;
        u.set(
            u.get(this, "menuButton")?,
            "x",
            u.add(&[
                u.path(this, &["name_tx", "textField", "textWidth"])?,
                u.path(this, &["name_tx", "x"])?,
                Number(7.0),
            ]),
        )?;
        let is_request = Flag(!u.path(this, &["data", "request"])?.missing());
        if u.truth(u.get(this, "background")?) {
            u.set(
                u.get(this, "background")?,
                "height",
                if u.truth(is_request) {
                    Number(54.0)
                } else {
                    Number(27.0)
                },
            )?;
        }
        u.set(
            u.get(this, "btn_acccept")?,
            "y",
            u.set(
                u.get(this, "btn_cancel")?,
                "y",
                if u.truth(is_request) {
                    Number(27.0)
                } else {
                    Number(0.0)
                },
            )?,
        )?;
        if u.truth(is_request) {
            u.send(
                u.get(this, "status_indicator")?,
                "gotoAndStop",
                &[u.text("invite")],
            )?;
        } else if u.truth(u.path(this, &["_data", "ignored"])?) {
            u.send(
                u.get(this, "status_indicator")?,
                "gotoAndStop",
                &[u.text("offline")],
            )?;
        } else if u.equals(u.path(this, &["_data", "status"])?, Number(0.0)) {
            u.send(
                u.get(this, "status_indicator")?,
                "gotoAndStop",
                &[u.text("online")],
            )?;
        } else if u.equals(u.path(this, &["_data", "status"])?, Number(1.0)) {
            u.send(
                u.get(this, "status_indicator")?,
                "gotoAndStop",
                &[u.text("ingame")],
            )?;
        } else {
            u.send(
                u.get(this, "status_indicator")?,
                "gotoAndStop",
                &[u.text("offline")],
            )?;
        }
        u.set(u.get(this, "status_tx")?, "text", u.text(""))?;
        u.set(u.get(this, "status_tx")?, "visible", Flag(false))?;
        if (u.truth(is_request)) && (u.truth(u.get(this, "enabled")?)) {
            u.set(u.get(this, "btn_acccept")?, "visible", Flag(true))?;
            u.set(u.get(this, "btn_cancel")?, "visible", Flag(true))?;
            can_answer = Flag(false);
            if !u.equals(u.path(this, &["_data", "sended"])?, Flag(true)) {
                can_answer = Flag(true);
            }
            if !u.equals(u.path(this, &["btn_acccept", "enabled"])?, can_answer) {
                u.set(u.get(this, "btn_acccept")?, "enabled", can_answer)?;
                u.send(u.get(this, "btn_acccept")?, "validateNow", &[])?;
            }
            if !u.equals(u.path(this, &["btn_cancel", "enabled"])?, can_answer) {
                u.set(u.get(this, "btn_cancel")?, "enabled", can_answer)?;
                u.send(u.get(this, "btn_cancel")?, "validateNow", &[])?;
            }
        } else {
            u.set(u.get(this, "btn_acccept")?, "visible", Flag(false))?;
            u.set(u.get(this, "btn_cancel")?, "visible", Flag(false))?;
            u.set(u.get(this, "btn_acccept")?, "enabled", Flag(false))?;
            u.set(u.get(this, "btn_cancel")?, "enabled", Flag(false))?;
        }
        u.set(
            u.get(this, "name_tx")?,
            "buttonMode",
            u.get(this, "enabled")?,
        )?;
        u.set(this, "selectable", Flag(false))?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.controls.ListItemBase", "configUI", &[])?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onClick")?,
            ],
        )?;
        if u.truth(u.get(this, "btn_ignore")?) {
            u.send(
                u.get(this, "btn_ignore")?,
                "addEventListener",
                &[u.text("buttonClick"), u.get(this, "handleCrossClick")?],
            )?;
        }
        u.set(u.get(this, "name_tx")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "name_tx")?, "mouseChildren", Flag(false))?;
        u.set(
            u.path(this, &["name_tx", "textField"])?,
            "mouseEnabled",
            Flag(false),
        )?;
        u.send(
            u.get(this, "btn_acccept")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "handleButtonClick")?],
        )?;
        u.send(
            u.get(this, "btn_cancel")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "handleButtonClick")?],
        )?;
        u.send(
            u.get(this, "menuButton")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "showContextMenu")?],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "btn_acccept")?, u.text("add")],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addButton",
            &[u.get(this, "btn_cancel")?, u.text("cancel")],
        )?;
        u.set(this, "selectable", Flag(false))?;
        Ok(Undefined)
    }

    fn show_context_menu(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let menu_items: Value;
        let player_name: Value;
        let already_ignored: Value;
        let in_friend_list: Value;
        let can_message: Value;
        let can_invite: Value;
        let is_stranger: Value;
        let already_friend: Value;
        let claim_options: Value;
        if !(u.truth(u.path(this, &["data", "ignored"])?)) {
            if u.equals(u.path(this, &["_data", "status"])?, Number(-1.0)) {
                return Ok(Undefined);
            }
            menu_items = u.list(&[]);
            player_name = u.coerce(u.path(this, &["data", "name"])?, Kind::String);
            already_ignored = Flag(u.truth(u.send(
                u.class("survarium.friends.FriendsMenu")?,
                "isIgnored",
                &[player_name],
            )?));
            in_friend_list = Flag(u.truth({
                let test = {
                    let test = {
                        let test = Flag(u.equals(u.path(this, &["_data", "status"])?, Number(0.0)));
                        if u.truth(test) {
                            test
                        } else {
                            Flag(u.equals(u.path(this, &["_data", "status"])?, Number(1.0)))
                        }
                    };
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.path(this, &["_data", "status"])?, Number(2.0)))
                    }
                };
                if u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.path(this, &["_data", "status"])?, Number(3.0)))
                }
            }));
            can_message = Flag(u.truth({
                let test = {
                    let test = Flag(u.equals(u.path(this, &["_data", "status"])?, Number(0.0)));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.path(this, &["_data", "status"])?, Number(1.0)))
                    }
                };
                if u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.path(this, &["_data", "status"])?, Number(4.0)))
                }
            }));
            can_invite = Flag(u.truth({
                let test = {
                    let test = Flag(u.equals(u.path(this, &["_data", "status"])?, Number(0.0)));
                    if u.truth(test) {
                        test
                    } else {
                        Flag(u.equals(u.path(this, &["_data", "status"])?, Number(1.0)))
                    }
                };
                if u.truth(test) {
                    test
                } else {
                    Flag(u.equals(u.path(this, &["_data", "status"])?, Number(3.0)))
                }
            }));
            is_stranger = Flag(u.path(this, &["_data", "status"])?.missing());
            if u.truth(is_stranger) {
                already_friend = Flag(u.truth(u.send(
                    u.class("survarium.friends.FriendsMenu")?,
                    "isFriend",
                    &[player_name],
                )?));
                if !(u.truth(already_friend)) {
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
                            ("click_function", u.get(this, "addToFriends")?),
                        ])],
                    )?;
                }
                if !(u.truth(already_ignored)) {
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
                }
            }
            if u.truth(can_message) {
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
                        ("click_function", u.get(this, "sendMessage")?),
                    ])],
                )?;
            }
            if u.truth(in_friend_list) {
                u.send(
                    menu_items,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("remove_from_friends")],
                            )?,
                        ),
                        ("click_function", u.get(this, "removeFriend")?),
                    ])],
                )?;
                if !(u.truth(already_ignored)) {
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
                }
                claim_options = u.list(&[]);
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
            }
            if (((u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "commander")?))
                && (!(u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isSquadFull")?))))
                && (((u.truth(in_friend_list)) && (u.truth(can_invite))) || (u.truth(is_stranger))))
                && (!(u.truth(u.send(
                    u.class("survarium.friends.SquadList")?,
                    "isInSquad",
                    &[player_name],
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
                        ("click_function", u.get(this, "askToJoinSquad")?),
                    ])],
                )?;
            }
            if ((u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isClanManager")?))
                || (u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isClanIviter")?)))
                && (!(u.truth(u.send(
                    u.class("survarium.clan.ClanWindow")?,
                    "isInClan",
                    &[player_name],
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
                                &[u.text("invite_to_clan")],
                            )?,
                        ),
                        ("click_function", u.get(this, "askToJoinClan")?),
                    ])],
                )?;
            }
            u.set(this, "highlighted", Flag(true))?;
            u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "show",
                &[menu_items, Number(0.0), Number(0.0), this],
            )?;
            u.send(
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "getInstance",
                    &[],
                )?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                    u.get(this, "deselect")?,
                ],
            )?;
            u.send(this, "askFriendRoom", &[menu_items])?;
        } else {
            u.set(this, "highlighted", Flag(true))?;
            u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "show",
                &[
                    u.list(&[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("remove_from_ignore")],
                            )?,
                        ),
                        ("click_function", u.get(this, "removeIgnored")?),
                    ])]),
                    Number(0.0),
                    Number(0.0),
                    this,
                ],
            )?;
            u.send(
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "getInstance",
                    &[],
                )?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                    u.get(this, "deselect")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn ask_to_join_clan(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("invite_player_to_clan"),
                u.path(this, &["data", "name"])?,
            ],
        )?;
        Ok(Undefined)
    }

    fn flag_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let option = Value::arg(args, 0);
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("comment_about_user"),
                u.path(this, &["data", "name"])?,
                u.get(option, "index")?,
                u.get(option, "subIndex")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn handle_button_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let answer = Number(f64::from(u.int(
            if u.equals(u.get(event, "target")?, u.get(this, "btn_acccept")?) {
                Number(0.0)
            } else {
                Number(1.0)
            },
        ) as u32));
        u.set(u.get(this, "btn_acccept")?, "enabled", Flag(false))?;
        u.set(u.get(this, "btn_cancel")?, "enabled", Flag(false))?;
        u.set(u.get(this, "_data")?, "sended", Flag(true))?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("Event")?, "CONNECT")?, Flag(true)],
            )?],
        )?;
        let message_type = Number(f64::from(u.int(u.path(this, &["_data", "type"])?) as u32));
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[
                u.text("important_message_read"),
                u.path(this, &["data", "id"])?,
                answer,
                message_type,
            ],
        )?;
        Ok(Undefined)
    }

    fn deselect(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "highlighted", Flag(false))?;
        u.send(
            u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "getInstance",
                &[],
            )?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "deselect")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !(u.truth(u.get(this, "data")?)) {
            return Ok(Undefined);
        }
        if (u.equals(u.get(event, "buttonIdx")?, Number(1.0)))
            && (u.truth(u.path(this, &["_data", "name"])?))
        {
            u.send(this, "showContextMenu", &[])?;
        }
        Ok(Undefined)
    }

    fn ask_friend_room(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let items = Value::arg(args, 0);
        u.set(this, "_roomItems", Null)?;
        if ((u
            .get(u.class("survarium.rooms.RoomsWindow")?, "me")?
            .missing())
            || (!(u.truth(u.get(this, "data")?))))
            || (!(u.truth(u.send(
                u.class("survarium.friends.FriendsMenu")?,
                "isFriend",
                &[u.string(u.path(this, &["data", "name"])?)],
            )?)))
        {
            return Ok(Undefined);
        }
        u.set(this, "_roomItems", items)?;
        u.set(
            this,
            "_roomFriend",
            Number(u.number(u.path(this, &["data", "id"])?)),
        )?;
        u.set(this, "_roomAskedAt", u.builtin(Builtin::Time, &[])?)?;
        u.send(
            u.get(u.class("survarium.rooms.RoomsWindow")?, "me")?,
            "askFriendRooms",
            &[u.get(this, "takeFriendRooms")?],
        )?;
        Ok(Undefined)
    }

    fn take_friend_rooms(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rooms = Value::arg(args, 0);

        let full: Value;
        let items = u.get(this, "_roomItems")?;
        u.set(this, "_roomItems", Null)?;
        if (items.missing())
            || (u.compare(
                Number(
                    (u.number(u.builtin(Builtin::Time, &[])?))
                        - (u.number(u.get(this, "_roomAskedAt")?)),
                ),
                Number(5000.0),
                Comparison::Greater,
            ))
        {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(rooms, "length")?, Comparison::Less) {
            u.iteration()?;
            if !u.equals(
                Number(u.number(u.get(u.at(rooms, i)?, "account")?)),
                u.get(this, "_roomFriend")?,
            ) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            u.set(this, "_friendRoom", u.at(rooms, i)?)?;
            if !(u.truth(u.send(
                u.class("survarium.player.LocalPlayerProfile")?,
                "mayPlay",
                &[],
            )?)) {
                return Ok(Undefined);
            }
            full = Flag(u.compare(
                u.get(u.at(rooms, i)?, "players")?,
                Number((u.number(u.get(u.at(rooms, i)?, "size")?)) * (2.0)),
                Comparison::GreaterEqual,
            ));
            u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "addItem",
                &[
                    items,
                    u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[if u.truth(full) {
                                    u.text("st_srp_rooms_queue_room")
                                } else {
                                    u.text("st_srp_rooms_join_room")
                                }],
                            )?,
                        ),
                        ("click_function", u.get(this, "joinFriendRoom")?),
                    ]),
                ],
            )?;
            return Ok(Undefined);
        }
        Ok(Undefined)
    }

    fn join_friend_room(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (!u
            .get(u.class("survarium.rooms.RoomsWindow")?, "me")?
            .missing())
            && (!u.get(this, "_friendRoom")?.missing())
        {
            u.send(
                u.get(u.class("survarium.rooms.RoomsWindow")?, "me")?,
                "joinFriend",
                &[u.get(this, "_friendRoom")?],
            )?;
        }
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_roomFriend", Number(0.0))?;
        u.base_init(this, "survarium.controls.ListItemBase", &[])?;
        Ok(Undefined)
    }
}

pub mod friend_list_render_s {
    use super::*;
    pub const FRIEND_LIST_RENDER_S: Panel = Panel {
        name: "survarium.friends.FriendListRenderS",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("nameTextfield", Kind::Reference),
            Field("statusIndicator", Kind::Reference),
            Method("setData", set_data),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_data = Value::arg(args, 0);
        u.set(this, "data", new_data)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "data")?)) {
            return Ok(Undefined);
        }
        u.set(
            u.get(this, "nameTextfield")?,
            "text",
            if u.truth(u.path(this, &["data", "abbr"])?) {
                u.add(&[
                    u.text("["),
                    u.path(this, &["data", "abbr"])?,
                    u.text("] "),
                    u.path(this, &["data", "name"])?,
                ])
            } else {
                u.path(this, &["data", "name"])?
            },
        )?;
        if u.truth(u.path(this, &["_data", "ignored"])?) {
            u.send(
                u.get(this, "statusIndicator")?,
                "gotoAndStop",
                &[u.text("offline")],
            )?;
        } else if u.equals(u.path(this, &["_data", "status"])?, Number(0.0)) {
            u.send(
                u.get(this, "statusIndicator")?,
                "gotoAndStop",
                &[u.text("online")],
            )?;
        } else if u.equals(u.path(this, &["_data", "status"])?, Number(1.0)) {
            u.send(
                u.get(this, "statusIndicator")?,
                "gotoAndStop",
                &[u.text("ingame")],
            )?;
        } else {
            u.send(
                u.get(this, "statusIndicator")?,
                "gotoAndStop",
                &[u.text("offline")],
            )?;
        }
        Ok(Undefined)
    }
}

pub mod friends_menu {
    use super::*;
    pub const FRIENDS_MENU: Panel = Panel {
        name: "survarium.friends.FriendsMenu",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[
            "survarium.interfaces.IFriendsList",
            "survarium.interfaces.ISubSystem",
        ],
        shared: &[
            Field("_statusMap", Kind::Reference),
            Field("_friends", Kind::Reference),
            Field("_ignored", Kind::Reference),
            Field("_invites", Kind::Reference),
            Method("getOnlineFriendsList", get_online_friends_list),
            Method("getFriendsList", get_friends_list),
            Method("getStatus", get_status),
            Method("isIgnored", is_ignored),
            Method("isFriend", is_friend),
            Method("getIgnoredPlayer", get_ignored_player),
            Method("getFriend", get_friend),
            Method("listedPlayer", listed_player),
            Method("isFriendOnline", is_friend_online),
            Method("filterOnlinePlayers", filter_online_players),
        ],
        instance: &[
            Field("_onFriends", Kind::Boolean),
            Field("_res", Kind::Reference),
            Field("_online", Kind::Uint),
            Field("labelTextField", Kind::Reference),
            Field("playersList", Kind::Reference),
            Field("friendsTab", Kind::Reference),
            Field("btn_friend", Kind::Reference),
            Field("btnFilter", Kind::Reference),
            Field("btnIgnore", Kind::Reference),
            Field("btn_close", Kind::Reference),
            Field("btnCancelSearch", Kind::Reference),
            Field("searchIcon", Kind::Reference),
            Field("loadingIndicator", Kind::Reference),
            Field("hintContainer", Kind::Reference),
            Field("text_inpput", Kind::Reference),
            Field("_separatorData", Kind::Reference),
            Field("_inFocus", Kind::Boolean),
            Field("_subsystemName", Kind::String),
            Field("_showOfflinePlayers", Kind::Boolean),
            Field("_showPlayerGroups", Kind::Boolean),
            Field("_useSearchAsFilter", Kind::Boolean),
            Field("_runtimeSearch", Kind::Boolean),
            Field("hintDelayed", Kind::Boolean),
            Write("enabled", set_enabled),
            Write("visible", set_visible),
            Read("subsystem_name", get_subsystem_name),
            Write("subsystem_name", set_subsystem_name),
            Read("subsystem_enable", get_subsystem_enable),
            Write("subsystem_enable", set_subsystem_enable),
            Read("subsystem_active", get_subsystem_active),
            Write("subsystem_active", set_subsystem_active),
            Write("x", set_x),
            Write("y", set_y),
            Method("getOnlineFriendsList", get_online_friends_list_2),
            Method("getFriendsList", get_friends_list_2),
            Method("cancelSearch", cancel_search),
            Method("setInvites", set_invites),
            Method("getPlayersOnline", get_players_online),
            Method("setPlayers", set_players),
            Method(
                "repalceFoundPlayersByFriends",
                repalce_found_players_by_friends,
            ),
            Method("fillFoundPlayers", fill_found_players),
            Method("handleInput", handle_input),
            Method("configUI", config_ui),
            Method("toggleOnlineFilter", toggle_online_filter),
            Method("toggleIgnoreFilter", toggle_ignore_filter),
            Method("draw", draw),
            Method("onNewIndex", on_new_index),
            Method("filterFriends", filter_friends),
            Method("closeMe", close_me),
            Method("closeComponent", close_component),
            Method("onFocusChange", on_focus_change),
            Method("afterFocusChange", after_focus_change),
            Method("onLocalization", on_localization),
            Method("onSelectBtn", on_select_btn),
            Method("keyDownHandler", key_down_handler),
            Method("filterPlayers", filter_players),
            Method("hideHint", hide_hint),
            Method("showHint", show_hint),
            Method("searchInputFr", search_input_fr),
            Method("onLostEnterFr", on_lost_enter_fr),
            Method("onStartEnterFr", on_start_enter_fr),
            Method("searchInput", search_input),
            Method("onLostEnter", on_lost_enter),
            Method("onStartEnter", on_start_enter),
            Method("findButtonClick", find_button_click),
            Method("requestPlayersList", request_players_list),
            Method("showSearch", show_search),
            Method("findPlayer", find_player),
            Method("addSeparators", add_separators),
            Method("gotoFriends", goto_friends),
            Method("gotoIgnored", goto_ignored),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_online_friends_list(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "filterOnlinePlayers", &[u.get(this, "_friends")?])
    }

    fn get_friends_list(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_friends")
    }

    fn get_status(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let status = Number(f64::from(u.int(Value::arg(args, 0))));
        if u.truth(u.at(u.get(this, "_statusMap")?, status)?) {
            return Ok(u.coerce(
                u.send(
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.at(u.get(this, "_statusMap")?, status)?],
                    )?,
                    "toUpperCase",
                    &[],
                )?,
                Kind::String,
            ));
        }
        Ok(u.text(""))
    }

    fn is_ignored(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player_name = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(
            !u.send(this, "getIgnoredPlayer", &[player_name])?.missing(),
        ))
    }

    fn is_friend(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player_name = u.coerce(Value::arg(args, 0), Kind::String);
        Ok(Flag(!u.send(this, "getFriend", &[player_name])?.missing()))
    }

    fn get_ignored_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player_name = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(
            this,
            "listedPlayer",
            &[u.get(this, "_ignored")?, player_name],
        )
    }

    fn get_friend(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player_name = u.coerce(Value::arg(args, 0), Kind::String);
        u.send(
            this,
            "listedPlayer",
            &[u.get(this, "_friends")?, player_name],
        )
    }

    fn listed_player(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);
        let player_name = u.coerce(Value::arg(args, 1), Kind::String);
        let mut player: Value;
        {
            let iteration_values = players;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                player = u.at(iteration_values, key_of)?;
                if u.equals(u.get(player, "name")?, player_name) {
                    return Ok(player);
                }
            }
        }
        Ok(Null)
    }

    fn is_friend_online(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player_name = u.coerce(Value::arg(args, 0), Kind::String);

        let mut i = Number(0.0);

        while u.compare(i, u.path(this, &["_friends", "length"])?, Comparison::Less) {
            u.iteration()?;
            if u.equals(
                player_name,
                u.get(u.at(u.get(this, "_friends")?, i)?, "name")?,
            ) {
                if !u.equals(
                    u.get(u.at(u.get(this, "_friends")?, i)?, "status")?,
                    Number(2.0),
                ) {
                    return Ok(Flag(true));
                }
                return Ok(Flag(false));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn filter_online_players(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);

        let mut i: Value;
        let online = u.list(&[]);
        if (u.truth(players)) && (u.truth(u.get(players, "length")?)) {
            i = Number(0.0);

            while u.compare(i, u.get(players, "length")?, Comparison::Less) {
                u.iteration()?;
                if !u.equals(u.get(u.at(players, i)?, "status")?, Number(2.0)) {
                    u.send(online, "push", &[u.at(players, i)?])?;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        Ok(online)
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.truth(value) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("subsystemEnabled")])?],
            )?;
        } else {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("subsystemDisabled")])?],
            )?;
        }
        u.base_set(this, "scaleform.clik.core.UIComponent", "enabled", value)?;
        Ok(Undefined)
    }

    fn set_visible(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if !(u.truth(value)) {
            u.send(
                this,
                "dispatchEvent",
                &[u.construct(u.class("Event")?, &[u.text("subsystemDeactivated")])?],
            )?;
        }
        u.base_set(this, "scaleform.clik.core.UIComponent", "visible", value)?;
        Ok(Undefined)
    }

    fn get_subsystem_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_subsystemName")?, Kind::String))
    }

    fn set_subsystem_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        u.set(this, "_subsystemName", value)?;
        Ok(Undefined)
    }

    fn get_subsystem_enable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "enabled")?)))
    }

    fn set_subsystem_enable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "enabled", value)?;
        Ok(Undefined)
    }

    fn get_subsystem_active(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.get(this, "visible")?;
            if !u.truth(test) {
                test
            } else {
                u.get(this, "parent")?
            }
        })))
    }

    fn set_subsystem_active(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("subsystemActivated")])?],
        )?;
        Ok(Undefined)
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

    fn get_online_friends_list_2(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.friends.FriendsMenu")?,
            "filterOnlinePlayers",
            &[u.get(u.class("survarium.friends.FriendsMenu")?, "_friends")?],
        )
    }

    fn get_friends_list_2(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("survarium.friends.FriendsMenu")?,
            "getFriendsList",
            &[],
        )
    }

    fn cancel_search(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "showSearch", &[Flag(true)])?;
        u.set(u.get(this, "text_inpput")?, "text", u.text(""))?;
        u.send(u.get(this, "text_inpput")?, "validateNow", &[])?;
        u.set(u.get(this, "stage")?, "focus", this)?;
        u.send(this, "onSelectBtn", &[])?;
        Ok(Undefined)
    }

    fn set_invites(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let invites = Value::arg(args, 0);
        u.set(
            u.class("survarium.friends.FriendsMenu")?,
            "_invites",
            invites,
        )?;
        u.send(this, "onSelectBtn", &[Null])?;
        Ok(Undefined)
    }

    fn get_players_online(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(u.get(this, "_online")?) as u32)))
    }

    fn set_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);
        let is_friends = Flag(u.truth(args.get(1).copied().unwrap_or(Flag(true))));

        if u.truth(is_friends) {
            u.set(
                u.class("survarium.friends.FriendsMenu")?,
                "_friends",
                u.construct(u.class("Array")?, &[])?,
            )?;
        } else {
            u.set(
                u.class("survarium.friends.FriendsMenu")?,
                "_ignored",
                u.construct(u.class("Array")?, &[])?,
            )?;
        }
        u.set(this, "_online", Number(0.0))?;
        let mut i = Number(0.0);

        while u.compare(i, u.get(players, "length")?, Comparison::Less) {
            u.iteration()?;
            u.set(
                u.at(players, i)?,
                "status_text",
                u.send(
                    u.class("survarium.friends.FriendsMenu")?,
                    "getStatus",
                    &[u.get(u.at(players, i)?, "status")?],
                )?,
            )?;
            if (u.truth(is_friends))
                && (!u.equals(u.get(u.at(players, i)?, "status")?, Number(2.0)))
            {
                u.set(
                    this,
                    "_online",
                    Number((u.number(u.get(this, "_online")?)) + 1.0),
                )?;
            }
            if u.truth(is_friends) {
                u.set(u.at(players, i)?, "ignored", Flag(false))?;
                u.send(
                    u.get(u.class("survarium.friends.FriendsMenu")?, "_friends")?,
                    "push",
                    &[u.at(players, i)?],
                )?;
            } else {
                u.set(u.at(players, i)?, "ignored", Flag(true))?;
                u.send(
                    u.get(u.class("survarium.friends.FriendsMenu")?, "_ignored")?,
                    "push",
                    &[u.at(players, i)?],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "onSelectBtn", &[])?;
        Ok(Undefined)
    }

    fn repalce_found_players_by_friends(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let found_players = Value::arg(args, 0);

        let mut key: Value;
        let mut friend: Value;
        let mut player: Value;
        if (!(u.truth(u.get(u.class("survarium.friends.FriendsMenu")?, "_friends")?)))
            || (!(u.truth(found_players)))
        {
            return Ok(Undefined);
        }
        let friends_by_id = u.construct(u.class("Object")?, &[])?;
        let friend_count = Number(f64::from(u.int(u.path(
            u.class("survarium.friends.FriendsMenu")?,
            &["_friends", "length"],
        )?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, friend_count, Comparison::Less) {
            u.iteration()?;
            friend = u.at(
                u.get(u.class("survarium.friends.FriendsMenu")?, "_friends")?,
                i,
            )?;
            u.put(friends_by_id, u.get(friend, "id")?, friend)?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        let found_count = Number(f64::from(u.int(u.get(found_players, "length")?) as u32));
        let mut j = Number(0.0);

        while u.compare(j, found_count, Comparison::Less) {
            u.iteration()?;
            player = u.at(found_players, j)?;
            if u.truth(u.at(friends_by_id, u.get(player, "id")?)?) {
                u.put(found_players, j, u.at(friends_by_id, u.get(player, "id")?)?)?;
                break;
            }
            j = Number(f64::from(u.int(Number((u.number(j)) + 1.0)) as u32));
        }
        {
            let iteration_values = friends_by_id;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                u.remove(friends_by_id, key)?;
            }
        }

        Ok(Undefined)
    }

    fn fill_found_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let found_players = Value::arg(args, 0);
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.send(this, "repalceFoundPlayersByFriends", &[found_players])?;
        u.set(
            u.get(this, "playersList")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[found_players],
            )?,
        )?;
        u.set(u.get(this, "playersList")?, "selectedIndex", Number(0.0))?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                0
            } else {
                1
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyDown"))
                    && u.compare(
                        u.path(this, &["text_inpput", "textField", "text", "length"])?,
                        Number(2.0),
                        Comparison::Greater,
                    )
                {
                    u.send(this, "hideHint", &[])?;
                    u.send(this, "requestPlayersList", &[])?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "btnFilter")?, "toggle", Flag(true))?;
        u.set(u.get(this, "btnFilter")?, "selected", Flag(true))?;
        u.send(
            u.get(this, "btnFilter")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "toggleOnlineFilter")?],
        )?;
        u.set(u.get(this, "btnIgnore")?, "toggle", Flag(true))?;
        u.set(u.get(this, "btnIgnore")?, "selected", Flag(false))?;
        u.send(
            u.get(this, "btnIgnore")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "toggleIgnoreFilter")?],
        )?;
        u.set(u.get(this, "playersList")?, "margin", Number(0.0))?;
        u.set(u.get(this, "playersList")?, "rowStep", Number(2.0))?;
        u.set(u.get(this, "playersList")?, "rowHeight", Number(27.0))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        let scroll_bar_class = u.cast(
            u.builtin(Builtin::Definition, &[u.text("SrvScrollBarSkinned")])?,
            u.class("Class")?,
        );
        let list_scroll_bar = u.construct(scroll_bar_class, &[])?;
        u.set(
            list_scroll_bar,
            "height",
            u.path(this, &["playersList", "height"])?,
        )?;
        u.set(list_scroll_bar, "y", u.path(this, &["playersList", "y"])?)?;
        u.set(
            list_scroll_bar,
            "x",
            Number(
                (u.number(u.plus(
                    u.path(this, &["playersList", "x"])?,
                    u.path(this, &["playersList", "width"])?,
                ))) - (u.number(u.get(list_scroll_bar, "width")?)),
            ),
        )?;
        u.send(this, "addChild", &[list_scroll_bar])?;
        u.set(u.get(this, "playersList")?, "scrollBar", list_scroll_bar)?;
        u.send(this, "findPlayer", &[])?;
        u.send(
            u.get(this, "btn_close")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "closeMe")?],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "onFocusChange")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onFocusChange")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn toggle_online_filter(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_showOfflinePlayers",
            u.path(this, &["btnFilter", "selected"])?,
        )?;
        u.send(this, "onSelectBtn", &[])?;
        Ok(Undefined)
    }

    fn toggle_ignore_filter(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onSelectBtn", &[])?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
            u.send(this, "onNewIndex", &[])?;
        }
        Ok(Undefined)
    }

    fn on_new_index(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn filter_friends(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onSelectBtn", &[])?;
        Ok(Undefined)
    }

    fn close_me(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "visible", Flag(false))?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.get(u.class("Event")?, "CLOSE")?])?],
        )?;
        Ok(Undefined)
    }

    fn close_component(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "onLostEnter", &[Null])?;
        u.set(u.class("MainScene")?, "activeComponent", Null)?;
        Ok(Undefined)
    }

    fn on_focus_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.set(
            this,
            "_inFocus",
            Flag(u.equals(
                u.get(event, "type")?,
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
            )),
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "afterFocusChange")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn after_focus_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "afterFocusChange")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_localization(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "text_inpput")?,
            "defaultText",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("players_list_filter_text")],
            )?,
        )?;
        u.set(
            u.get(this, "btnFilter")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "btnIgnore")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.set(
            u.get(this, "btnFilter")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("checkbox_show_offline_players")],
                )?,
            )]),
        )?;
        u.set(
            u.get(this, "btnIgnore")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("ignored")],
                )?,
            )]),
        )?;
        u.set(
            u.path(this, &["hintContainer", "textField"])?,
            "text",
            u.send(
                u.class("survarium.data.LocalizationData")?,
                "getName",
                &[u.text("friend_search_hint")],
            )?,
        )?;
        Ok(Undefined)
    }

    fn on_select_btn(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(u.path(this, &["btnIgnore", "selected"])?, Flag(false)) {
            u.send(this, "gotoFriends", &[])?;
        } else {
            u.send(this, "gotoIgnored", &[])?;
        }
        u.send(this, "onNewIndex", &[])?;
        Ok(Undefined)
    }

    fn key_down_handler(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if (u.equals(
            u.get(event, "keyCode")?,
            u.get(u.class("Keyboard")?, "ENTER")?,
        )) && (u.compare(
            u.path(this, &["text_inpput", "textField", "text", "length"])?,
            Number(2.0),
            Comparison::Greater,
        )) {
            u.send(this, "hideHint", &[])?;
            u.send(this, "requestPlayersList", &[])?;
        }
        Ok(Undefined)
    }

    fn filter_players(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);
        let mut filter_text = u.coerce(Value::arg(args, 1), Kind::String);

        let mut i: Value;
        let mut player_name: Value;
        let matches = u.list(&[]);
        if (u.equals(filter_text, u.path(this, &["text_inpput", "defaultText"])?))
            || (u.equals(filter_text, u.text("")))
        {
            return Ok(players);
        }
        filter_text = u.coerce(u.send(filter_text, "toLowerCase", &[])?, Kind::String);
        if (u.truth(players)) && (u.truth(u.get(players, "length")?)) {
            i = Number(0.0);

            while u.compare(i, u.get(players, "length")?, Comparison::Less) {
                u.iteration()?;
                player_name = u.coerce(
                    u.send(
                        u.cast(u.get(u.at(players, i)?, "name")?, u.class("String")?),
                        "toLowerCase",
                        &[],
                    )?,
                    Kind::String,
                );
                if !u.equals(
                    u.send(player_name, "indexOf", &[filter_text])?,
                    Number(-1.0),
                ) {
                    u.send(matches, "push", &[u.at(players, i)?])?;
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        Ok(matches)
    }

    fn hide_hint(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("com.greensock.TweenLite")?,
            "killTweensOf",
            &[u.get(this, "hintContainer")?],
        )?;
        if !u.equals(u.path(this, &["hintContainer", "alpha"])?, Number(0.0)) {
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    u.get(this, "hintContainer")?,
                    Number(0.3),
                    u.record(&[("alpha", Number(0.0))]),
                ],
            )?;
        }
        u.set(this, "hintDelayed", Flag(false))?;
        Ok(Undefined)
    }

    fn show_hint(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "hintDelayed", Flag(true))?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "hintContainer")?,
                Number(0.3),
                u.record(&[("delay", Number(1.5)), ("alpha", Number(1.0))]),
            ],
        )?;
        Ok(Undefined)
    }

    fn search_input_fr(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut players: Value;
        if u.truth(u.get(this, "_runtimeSearch")?) {
            u.set(u.get(this, "hintContainer")?, "visible", Flag(true))?;
            u.set(u.get(this, "hintContainer")?, "alpha", Number(0.0))?;
            if (u.equals(u.path(this, &["hintContainer", "alpha"])?, Number(0.0)))
                && (!(u.truth(u.get(this, "hintDelayed")?)))
            {
                u.send(this, "showHint", &[])?;
            } else {
                u.send(this, "hideHint", &[])?;
                u.send(this, "showHint", &[])?;
            }
            if u.compare(
                u.path(this, &["text_inpput", "textField", "text", "length"])?,
                Number(0.0),
                Comparison::Greater,
            ) {
                if u.truth(u.get(this, "_useSearchAsFilter")?) {
                    players = if true {
                        u.get(u.class("survarium.friends.FriendsMenu")?, "_friends")?
                    } else {
                        u.get(u.class("survarium.friends.FriendsMenu")?, "_ignored")?
                    };
                    if !(u.truth(u.get(this, "_showOfflinePlayers")?)) {
                        players = u.send(
                            u.class("survarium.friends.FriendsMenu")?,
                            "filterOnlinePlayers",
                            &[players],
                        )?;
                    }
                    u.set(u.get(this, "_res")?, "length", Number(0.0))?;
                    if (true)
                        && (u.truth(u.get(u.class("survarium.friends.FriendsMenu")?, "_invites")?))
                    {
                        u.set(
                            this,
                            "_res",
                            u.send(
                                u.get(this, "_res")?,
                                "concat",
                                &[u.send(
                                    this,
                                    "filterPlayers",
                                    &[
                                        u.get(
                                            u.class("survarium.friends.FriendsMenu")?,
                                            "_invites",
                                        )?,
                                        u.path(this, &["text_inpput", "textField", "text"])?,
                                    ],
                                )?],
                            )?,
                        )?;
                    }
                    u.set(
                        this,
                        "_res",
                        u.send(
                            u.get(this, "_res")?,
                            "concat",
                            &[u.send(
                                this,
                                "filterPlayers",
                                &[
                                    players,
                                    u.path(this, &["text_inpput", "textField", "text"])?,
                                ],
                            )?],
                        )?,
                    )?;
                    if u.truth(u.get(this, "_showPlayerGroups")?) {
                        u.send(this, "addSeparators", &[u.get(this, "_res")?])?;
                    }
                    u.set(
                        u.get(this, "playersList")?,
                        "dataProvider",
                        u.construct(
                            u.class("scaleform.clik.data.DataProvider")?,
                            &[u.get(this, "_res")?],
                        )?,
                    )?;
                } else {
                    u.send(this, "requestPlayersList", &[])?;
                }
            } else {
                u.send(this, "onSelectBtn", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn on_lost_enter_fr(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.equals(
            u.path(this, &["text_inpput", "textField", "text"])?,
            u.text(""),
        ) {
            u.send(
                u.path(this, &["text_inpput", "textField"])?,
                "addEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                    u.get(this, "onStartEnterFr")?,
                ],
            )?;
        }
        u.send(this, "hideHint", &[])?;
        Ok(Undefined)
    }

    fn on_start_enter_fr(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "removeEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "onStartEnterFr")?,
            ],
        )?;
        u.set(u.get(this, "text_inpput")?, "text", u.text(""))?;
        Ok(Undefined)
    }

    fn search_input(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn on_lost_enter(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn on_start_enter(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn find_button_click(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn request_players_list(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let search_text = u.coerce(
            u.path(this, &["text_inpput", "textField", "text"])?,
            Kind::String,
        );
        if (u.compare(u.get(search_text, "length")?, Number(3.0), Comparison::Less))
            || (u.equals(search_text, u.path(this, &["text_inpput", "defaultText"])?))
        {
            return Ok(Undefined);
        }
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("Event")?, "CONNECT")?, Flag(true)],
            )?],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("find_players"), search_text],
        )?;
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndPlay",
            &[Number(1.0)],
        )?;
        u.send(this, "showSearch", &[Flag(false)])?;
        Ok(Undefined)
    }

    fn show_search(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let show = Flag(u.truth(Value::arg(args, 0)));
        u.set(u.get(this, "searchIcon")?, "visible", show)?;
        u.set(
            u.get(this, "btnCancelSearch")?,
            "enabled",
            Flag(!(u.truth(show))),
        )?;
        u.set(
            u.get(this, "btnCancelSearch")?,
            "visible",
            Flag(!(u.truth(show))),
        )?;
        Ok(Undefined)
    }

    fn find_player(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn add_separators(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let players = Value::arg(args, 0);

        let mut i: Value;
        let mut separator: Value;
        let mut last_status = Number(f64::from(u.int(Number(-1.0))));
        if u.truth(players) {
            i = Number(0.0);

            while u.compare(i, u.get(players, "length")?, Comparison::Less) {
                u.iteration()?;
                if u.truth(u.at(players, i)?)
                    && !u.equals(last_status, u.get(u.at(players, i)?, "status")?)
                {
                    separator = u.record(&[
                        ("status_text", u.get(u.at(players, i)?, "status_text")?),
                        ("isSeparator", Flag(true)),
                        ("status", Number(-1.0)),
                    ]);
                    last_status = Number(f64::from(u.int(u.get(u.at(players, i)?, "status")?)));
                    u.send(players, "splice", &[i, Number(0.0), separator])?;
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        Ok(Undefined)
    }

    fn goto_friends(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_onFriends", Flag(true))?;
        let mut rows = u.construct(u.class("Array")?, &[])?;
        if ((true) && (u.truth(u.get(u.class("survarium.friends.FriendsMenu")?, "_invites")?)))
            && (u.truth(u.path(
                u.class("survarium.friends.FriendsMenu")?,
                &["_invites", "length"],
            )?))
        {
            rows = u.send(
                u.get(u.class("survarium.friends.FriendsMenu")?, "_invites")?,
                "concat",
                &[],
            )?;
        }
        let friends = if u.truth(u.get(this, "_showOfflinePlayers")?) {
            u.get(u.class("survarium.friends.FriendsMenu")?, "_friends")?
        } else {
            u.send(
                u.class("survarium.friends.FriendsMenu")?,
                "filterOnlinePlayers",
                &[u.get(u.class("survarium.friends.FriendsMenu")?, "_friends")?],
            )?
        };
        if u.truth(friends) {
            u.send(
                friends,
                "sortOn",
                &[u.list(&[u.text("status"), u.text("name")])],
            )?;
        }
        rows = u.send(
            rows,
            "concat",
            &[u.send(
                this,
                "filterPlayers",
                &[
                    friends,
                    u.path(this, &["text_inpput", "textField", "text"])?,
                ],
            )?],
        )?;
        if u.truth(u.get(this, "_showPlayerGroups")?) {
            u.send(this, "addSeparators", &[rows])?;
        }
        let scroll_position = Number(f64::from(u.int(
            if u.truth(u.path(this, &["playersList", "scrollBar"])?) {
                u.path(this, &["playersList", "scrollBar", "position"])?
            } else {
                Number(0.0)
            },
        )));
        u.set(
            u.get(this, "playersList")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[rows])?,
        )?;
        u.send(u.get(this, "playersList")?, "validateNow", &[])?;
        if u.truth(u.path(this, &["playersList", "scrollBar"])?) {
            u.set(
                u.path(this, &["playersList", "scrollBar"])?,
                "position",
                scroll_position,
            )?;
        }
        Ok(Undefined)
    }

    fn goto_ignored(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_onFriends", Flag(false))?;
        _ = u.construct(u.class("Array")?, &[])?;
        let rows = u.send(
            this,
            "filterPlayers",
            &[
                u.get(u.class("survarium.friends.FriendsMenu")?, "_ignored")?,
                u.path(this, &["text_inpput", "textField", "text"])?,
            ],
        )?;
        u.set(
            u.get(this, "playersList")?,
            "dataProvider",
            u.construct(u.class("scaleform.clik.data.DataProvider")?, &[rows])?,
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_statusMap",
            u.list(&[
                u.text("friend_state_lobby"),
                u.text("friend_state_game"),
                u.text("friend_state_offline"),
                u.text("friend_state_away"),
                u.text("friend_invite"),
            ]),
        )?;
        u.set(this, "_friends", u.list(&[]))?;
        u.set(this, "_ignored", u.list(&[]))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_onFriends", Flag(true))?;
        u.set(this, "_res", u.construct(u.class("Array")?, &[])?)?;
        u.set(
            this,
            "_separatorData",
            u.record(&[("text", u.text("online")), ("isSeparator", Flag(true))]),
        )?;
        u.set(this, "_showOfflinePlayers", Flag(true))?;
        u.set(this, "_showPlayerGroups", Flag(true))?;
        u.set(this, "_useSearchAsFilter", Flag(true))?;
        u.set(this, "_runtimeSearch", Flag(true))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.send(
            u.get(this, "btnCancelSearch")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "cancelSearch")?],
        )?;
        u.set(u.get(this, "btnCancelSearch")?, "enabled", Flag(false))?;
        u.set(u.get(this, "btnCancelSearch")?, "visible", Flag(false))?;
        let format = u.send(u.get(this, "text_inpput")?, "getTextFormat", &[])?;
        u.set(
            u.path(this, &["text_inpput", "textField"])?,
            "defaultTextFormat",
            format,
        )?;
        u.set(u.get(this, "hintContainer")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "hintContainer")?, "mouseChildren", Flag(false))?;
        u.set(
            u.get(this, "loadingIndicator")?,
            "mouseEnabled",
            Flag(false),
        )?;
        u.set(
            u.get(this, "loadingIndicator")?,
            "mouseChildren",
            Flag(false),
        )?;
        u.set(u.get(this, "hintContainer")?, "visible", Flag(false))?;
        u.send(
            u.get(this, "searchIcon")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "requestPlayersList")?,
            ],
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[
                u.get(this, "onLocalization")?,
                u.text("enter_search_player_name"),
            ],
        )?;
        u.send(
            u.get(this, "loadingIndicator")?,
            "gotoAndStop",
            &[Number(1.0)],
        )?;
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "onStartEnterFr")?,
            ],
        )?;
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onLostEnterFr")?,
            ],
        )?;
        u.send(
            u.path(this, &["text_inpput", "textField"])?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "CHANGE")?,
                u.get(this, "searchInputFr")?,
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod squad_invite_list {
    use super::*;
    pub const SQUAD_INVITE_LIST: Panel = Panel {
        name: "survarium.friends.SquadInviteList",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["scaleform.clik.interfaces.IDataRenderer"],
        shared: &[
            Field("SQUAD_INVITE", Kind::Uint),
            Field("MATCH_INVITE", Kind::Uint),
            Field("CLAN_INVITE", Kind::Uint),
        ],
        instance: &[
            Field("list", Kind::Reference),
            Field("scrollBar", Kind::Reference),
            Field("_data", Kind::Reference),
            Field("_scrollBarEnabled", Kind::Boolean),
            Method("configUI", config_ui),
            Method("onInviteItemClick", on_invite_item_click),
            Method("addInvite", add_invite),
            Method("hideScrollBar", hide_scroll_bar),
            Method("removeInvite", remove_invite),
            Write("data", set_data),
            Read("data", get_data),
            Method("draw", draw),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(u.get(this, "list")?, "maskAutoResize", Flag(true))?;
        u.send(
            u.get(this, "list")?,
            "addEventListener",
            &[u.text("itemClick"), u.get(this, "onInviteItemClick")?],
        )?;
        Ok(Undefined)
    }

    fn on_invite_item_click(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let mut can_accept = Flag(false);

        let invite = u.get(event, "itemData")?;
        if u.truth(invite) {
            if u.equals(
                u.get(invite, "type")?,
                u.get(
                    u.class("survarium.friends.SquadInviteList")?,
                    "SQUAD_INVITE",
                )?,
            ) {
                can_accept = Flag(u.truth({
                    let test = Flag(
                        !(u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isInSquad")?)),
                    );
                    if !u.truth(test) {
                        test
                    } else {
                        Flag(
                            !(u.truth(
                                u.get(u.class("survarium.controls.PlayerInfo")?, "isInTeam")?,
                            )),
                        )
                    }
                }));
            } else if u.equals(
                u.get(invite, "type")?,
                u.get(
                    u.class("survarium.friends.SquadInviteList")?,
                    "MATCH_INVITE",
                )?,
            ) {
                can_accept = Flag(
                    !(u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isInSquad")?)),
                );
            } else {
                can_accept = Flag(u.equals(
                    u.send(u.class("survarium.clan.ClanWindow")?, "getState", &[])?,
                    Number(0.0),
                ));
            }
        }
        if !(u.truth(u.get(event, "itemData")?)) {
            return Ok(Undefined);
        }
        u.set(u.get(event, "itemData")?, "acceptable", can_accept)?;
        u.send(
            u.class("survarium.controls.Message")?,
            "showMessage",
            &[u.text("invite"), u.get(event, "itemData")?, Flag(true)],
        )?;
        Ok(Undefined)
    }

    fn add_invite(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let invite = Value::arg(args, 0);

        u.send(u.get(this, "_data")?, "unshift", &[invite])?;
        u.set(
            u.get(this, "list")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(this, "_data")?],
            )?,
        )?;
        u.send(u.get(this, "list")?, "playScrollTween", &[])?;
        u.send(u.get(this, "list")?, "validateNow", &[])?;
        let is_scrollable = Flag(u.truth(u.send(u.get(this, "list")?, "getScrollable", &[])?));
        if (!(u.truth(u.get(this, "_scrollBarEnabled")?))) && (u.truth(is_scrollable)) {
            u.set(this, "_scrollBarEnabled", Flag(true))?;
            u.set(u.get(this, "scrollBar")?, "visible", Flag(true))?;
            u.set(u.get(this, "scrollBar")?, "alpha", Number(0.0))?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    u.get(this, "list")?,
                    Number(0.2),
                    u.record(&[(
                        "x",
                        u.add(&[
                            u.path(this, &["list", "x"])?,
                            u.path(this, &["scrollBar", "width"])?,
                            Number(4.0),
                        ]),
                    )]),
                ],
            )?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    u.get(this, "scrollBar")?,
                    Number(0.2),
                    u.record(&[
                        (
                            "x",
                            u.add(&[
                                u.path(this, &["scrollBar", "x"])?,
                                u.path(this, &["scrollBar", "width"])?,
                                Number(4.0),
                            ]),
                        ),
                        ("alpha", Number(1.0)),
                    ]),
                ],
            )?;
        } else if (u.truth(u.get(this, "_scrollBarEnabled")?)) && (!(u.truth(is_scrollable))) {
            u.set(this, "_scrollBarEnabled", Flag(false))?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    u.get(this, "list")?,
                    Number(0.2),
                    u.record(&[(
                        "x",
                        Number(
                            ((u.number(u.path(this, &["list", "x"])?))
                                - (u.number(u.path(this, &["scrollBar", "width"])?)))
                                - (4.0),
                        ),
                    )]),
                ],
            )?;
            u.send(
                u.class("com.greensock.TweenLite")?,
                "to",
                &[
                    u.get(this, "scrollBar")?,
                    Number(0.2),
                    u.record(&[
                        (
                            "x",
                            Number(
                                ((u.number(u.path(this, &["scrollBar", "x"])?))
                                    - (u.number(u.path(this, &["scrollBar", "width"])?)))
                                    - (4.0),
                            ),
                        ),
                        ("alpha", Number(0.0)),
                        ("onComplete", u.get(this, "hideScrollBar")?),
                    ]),
                ],
            )?;
        }
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn hide_scroll_bar(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "scrollBar")?, "visible", Flag(false))?;
        Ok(Undefined)
    }

    fn remove_invite(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let invite_id = Number(f64::from(u.int(Value::arg(args, 0)) as u32));

        let count = Number(f64::from(u.int(u.path(this, &["_data", "length"])?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            if u.equals(u.get(u.at(u.get(this, "_data")?, i)?, "id")?, invite_id) {
                u.send(u.get(this, "_data")?, "splice", &[i, Number(1.0)])?;
                break;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.send(this, "invalidateData", &[])?;
        u.set(
            u.get(this, "list")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(this, "_data")?],
            )?,
        )?;
        u.send(u.get(this, "list")?, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_data", u.cast(value, u.class("Array")?))?;
        u.set(
            u.get(this, "list")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(this, "_data")?],
            )?,
        )?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "draw", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "SQUAD_INVITE", Number(1.0))?;
        u.set(this, "MATCH_INVITE", Number(4.0))?;
        u.set(this, "CLAN_INVITE", Number(3.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_data", u.list(&[]))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod squad_list {
    use super::*;
    pub const SQUAD_LIST: Panel = Panel {
        name: "survarium.friends.SquadList",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &[],
        shared: &[
            Field("MAX_SQUAD_MEMBERS", Kind::Int),
            Field("_squadList", Kind::Reference),
            Method("isInSquad", is_in_squad),
        ],
        instance: &[
            Field("list", Kind::Reference),
            Field("textFieldLabel", Kind::Reference),
            Field("searchComponent", Kind::Reference),
            Field("background", Kind::Reference),
            Field("overlay", Kind::Reference),
            Field("border", Kind::Reference),
            Field("arrow", Kind::Reference),
            Field("lockIcon", Kind::Reference),
            Field("htntArea", Kind::Reference),
            Field("_inFocus", Kind::Boolean),
            Field("_squadTypes", Kind::Reference),
            Field("_squadWeapons", Kind::Reference),
            Field("_friendsList", Kind::Reference),
            Field("_hidden", Kind::Boolean),
            Method("setFriendsList", set_friends_list),
            Method("lock", lock),
            Method("handleInput", handle_input),
            Method("onLocalization", on_localization),
            Method("closeComponent", close_component),
            Method("searchInput", search_input),
            Method("requestPlayersList", request_players_list),
            Method("keyDownHandler", key_down_handler),
            Method("addFriend", add_friend),
            Method("onNewIndex", on_new_index),
            Method("onLostEnter", on_lost_enter),
            Method("onStartEnter", on_start_enter),
            Method("configUI", config_ui),
            Method("onFocusChange", on_focus_change),
            Method("afterFocusChange", after_focus_change),
            Method("updateBordrerHint", update_bordrer_hint),
            Method("onRenderReaction", on_render_reaction),
            Method("updateSize", update_size),
            Method("onItemClick", on_item_click),
            Method("set_squad_player_type", set_squad_player_type),
            Method("set_squad_player", set_squad_player),
            Method("remove_squad_player", remove_squad_player),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn is_in_squad(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let player_name = u.coerce(Value::arg(args, 0), Kind::String);

        let mut member: Value;
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(this, &["_squadList", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            member = u.at(u.get(this, "_squadList")?, i)?;
            if (u.truth(member)) && (u.equals(u.get(member, "name")?, player_name)) {
                return Ok(Flag(true));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Flag(false))
    }

    fn set_friends_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let friends_list = Value::arg(args, 0);
        u.set(this, "_friendsList", friends_list)?;
        Ok(Undefined)
    }

    fn lock(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let locked = Flag(u.truth(Value::arg(args, 0)));
        u.set(
            u.get(this, "textFieldLabel")?,
            "alpha",
            if u.truth(locked) {
                Number(0.6)
            } else {
                Number(1.0)
            },
        )?;
        u.set(u.get(this, "list")?, "enabled", Flag(!(u.truth(locked))))?;
        if (u.truth(locked)) && (u.truth(u.path(this, &["searchComponent", "visible"])?)) {
            u.send(this, "closeComponent", &[])?;
        }
        u.set(
            u.get(this, "htntArea")?,
            "visible",
            u.set(u.get(this, "lockIcon")?, "visible", locked)?,
        )?;
        if u.truth(locked) {
            u.set(
                u.get(this, "htntArea")?,
                "tipData",
                u.record(&[(
                    "name",
                    u.send(
                        u.class("survarium.data.LocalizationData")?,
                        "getName",
                        &[u.text("squad_list_locked_hint")],
                    )?,
                )]),
            )?;
        }
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        if u.truth(u.send(event, "isDefaultPrevented", &[])?) {
            return Ok(Undefined);
        }
        let details = u.get(event, "details")?;
        _ = Number(f64::from(u.int(u.get(details, "controllerIndex")?) as u32));
        'choice1: {
            let case_value = u.get(details, "code")?;
            let choice = if case_value == u.get(u.class("Keyboard")?, "BACK")? {
                0
            } else {
                1
            };
            if choice == 0 {
                if u.equals(u.get(details, "value")?, u.text("keyUp"))
                    && (u.equals(u.path(this, &["searchComponent", "visible"])?, Flag(true)))
                    && (!(u.is(u.path(this, &["stage", "focus"])?, u.class("TextField")?)))
                {
                    u.send(this, "closeComponent", &[Null])?;
                    u.send(event, "preventDefault", &[])?;
                }
                break 'choice1;
            }
        }
        Ok(Undefined)
    }

    fn on_localization(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "border")?,
            "tooltipRendererName",
            u.text("SrvTextHintRenderer"),
        )?;
        u.send(this, "updateBordrerHint", &[])?;
        Ok(Undefined)
    }

    fn close_component(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(u.get(this, "searchComponent")?, "visible", Flag(false))?;
        u.send(u.get(this, "searchComponent")?, "cleanUp", &[])?;
        u.send(this, "onLostEnter", &[Null])?;
        u.set(u.class("MainScene")?, "activeComponent", Null)?;
        u.send(
            u.class("survarium.controls.Modals")?,
            "leave",
            &[u.get(this, "searchComponent")?],
        )?;
        Ok(Undefined)
    }

    fn search_input(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn request_players_list(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn key_down_handler(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn add_friend(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = args.first().copied().unwrap_or(Null);

        let player: Value;
        if (!(u.truth(event)))
            || ((u.truth(u.send(
                u.class("survarium.controls.SrvContextMenu")?,
                "getInstance",
                &[],
            )?)) && (u.truth(u.get(
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "getInstance",
                    &[],
                )?,
                "parent",
            )?)))
        {
            return Ok(Undefined);
        }
        let item_data = u.get(event, "itemData")?;
        if (u.truth(item_data))
            && (!(u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isSquadFull")?)))
        {
            player = item_data;
            u.send(
                u.class("ExternalInterface")?,
                "call",
                &[u.text("invite_to_squad"), u.get(player, "name")?],
            )?;
        }
        u.send(u.get(this, "searchComponent")?, "cleanUp", &[])?;
        u.set(u.get(this, "searchComponent")?, "visible", Flag(false))?;
        u.send(this, "onLostEnter", &[Null])?;
        Ok(Undefined)
    }

    fn on_new_index(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn on_lost_enter(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn on_start_enter(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.set(u.get(this, "overlay")?, "mouseEnabled", Flag(false))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.set(u.get(this, "arrow")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "arrow")?, "mouseChildren", Flag(false))?;
        u.set(u.get(this, "arrow")?, "visible", Flag(false))?;
        u.set(u.get(this, "border")?, "visible", Flag(false))?;
        u.set(
            u.get(this, "lockIcon")?,
            "visible",
            u.set(u.get(this, "htntArea")?, "visible", Flag(false))?,
        )?;
        u.set(
            u.get(this, "htntArea")?,
            "tooltipRendererName",
            u.text("SrvProfileTipRenderer"),
        )?;
        {
            let target_obj = u.get(this, "arrow")?;
            u.set(
                target_obj,
                "scaleX",
                Number(-(u.number(u.get(target_obj, "scaleX")?))),
            )?
        };
        u.send(
            u.path(this, &["searchComponent", "playersList"])?,
            "addEventListener",
            &[u.text("itemClick"), u.get(this, "addFriend")?],
        )?;
        u.send(
            u.path(this, &["searchComponent", "playersList"])?,
            "addEventListener",
            &[u.text("listIndexChange"), u.get(this, "onNewIndex")?],
        )?;
        u.send(
            u.path(this, &["searchComponent", "btnClose"])?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "closeComponent")?],
        )?;
        u.set(
            u.get(u.class("survarium.friends.SquadList")?, "_squadList")?,
            "length",
            Number(1.0),
        )?;
        u.set(
            u.get(this, "list")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(u.class("survarium.friends.SquadList")?, "_squadList")?],
            )?,
        )?;
        u.set(
            u.get(this, "textFieldLabel")?,
            "defaultTextFormat",
            u.send(u.get(this, "textFieldLabel")?, "getTextFormat", &[])?,
        )?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addTextField",
            &[u.get(this, "textFieldLabel")?, u.text("squad")],
        )?;
        u.send(
            u.get(this, "list")?,
            "addEventListener",
            &[u.text("itemClick"), u.get(this, "onItemClick")?],
        )?;
        u.set(u.get(this, "searchComponent")?, "visible", Flag(false))?;
        u.send(
            u.class("survarium.data.LocalizationData")?,
            "addCallback",
            &[
                u.get(this, "onLocalization")?,
                u.text("enter_search_player_name"),
            ],
        )?;
        u.send(this, "updateSize", &[])?;
        u.send(
            u.get(this, "border")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onRenderReaction")?],
        )?;
        u.set(u.get(this, "border")?, "preventAutosizing", Flag(true))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "onFocusChange")?,
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "onFocusChange")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn on_focus_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.set(
            this,
            "_inFocus",
            Flag(u.equals(
                u.get(event, "type")?,
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
            )),
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "afterFocusChange")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn after_focus_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "afterFocusChange")?,
            ],
        )?;
        if (u.truth(u.get(this, "_inFocus")?))
            && (u.truth(u.path(this, &["searchComponent", "visible"])?))
        {
            u.set(
                u.class("MainScene")?,
                "activeComponent",
                u.get(this, "searchComponent")?,
            )?;
        } else {
            u.set(u.class("MainScene")?, "activeComponent", Null)?;
        }
        Ok(Undefined)
    }

    fn update_bordrer_hint(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            u.get(this, "border")?,
            "data",
            u.record(&[(
                "name",
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[if u.truth(u.get(this, "_hidden")?) {
                        u.text("show_squad_list")
                    } else {
                        u.text("hide_squad_list")
                    }],
                )?,
            )]),
        )?;
        Ok(Undefined)
    }

    fn on_render_reaction(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_hidden", Flag(!(u.truth(u.get(this, "_hidden")?))))?;
        u.send(this, "updateBordrerHint", &[])?;
        {
            let target_obj = u.get(this, "arrow")?;
            u.set(
                target_obj,
                "scaleX",
                Number(-(u.number(u.get(target_obj, "scaleX")?))),
            )?
        };
        let offset = Number(f64::from(u.int(Number(
            (-75.0) * (u.number(u.path(this, &["arrow", "scaleX"])?)),
        ))));
        {
            let target_obj = u.get(this, "layoutData")?;
            u.set(
                target_obj,
                "offsetH",
                u.plus(u.get(target_obj, "offsetH")?, offset),
            )?
        };
        u.send(this, "closeComponent", &[])?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                this,
                Number(0.2),
                u.record(&[("x", u.plus(u.get(this, "x")?, offset))]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "border")?,
                Number(0.2),
                u.record(&[(
                    "x",
                    if u.truth(u.get(this, "_hidden")?) {
                        Number((93.0) - (7.0))
                    } else {
                        Number(93.0)
                    },
                )]),
            ],
        )?;
        u.send(
            u.class("com.greensock.TweenLite")?,
            "to",
            &[
                u.get(this, "arrow")?,
                Number(0.2),
                u.record(&[(
                    "x",
                    if u.truth(u.get(this, "_hidden")?) {
                        Number((101.0) - (7.0))
                    } else {
                        Number(101.0)
                    },
                )]),
            ],
        )?;
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("sound_play"), Number(16.0)],
        )?;
        Ok(Undefined)
    }

    fn update_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut member: Value;
        _ = Flag(
            !u.at(
                u.path(this, &["list", "dataProvider"])?,
                Number((u.number(u.path(this, &["list", "dataProvider", "length"])?)) - (1.0)),
            )?
            .missing(),
        );
        u.set(
            u.get(this, "list")?,
            "height",
            Number(
                (u.number(u.path(this, &["list", "dataProvider", "length"])?))
                    * (u.number(u.path(this, &["list", "rowHeight"])?)),
            ),
        )?;
        u.send(u.get(this, "list")?, "validateNow", &[])?;
        u.set(
            u.get(this, "background")?,
            "height",
            u.plus(
                Number(
                    (u.number(u.path(this, &["list", "dataProvider", "length"])?))
                        * (u.number(u.path(this, &["list", "rowHeight"])?)),
                ),
                Number(48.0),
            ),
        )?;
        u.send(
            u.get(this, "border")?,
            "setActualSize",
            &[
                u.path(this, &["border", "width"])?,
                Number((u.number(u.path(this, &["background", "height"])?)) - (16.0)),
            ],
        )?;
        u.set(
            u.get(this, "arrow")?,
            "y",
            u.plus(
                Number(
                    (((u.number(u.path(this, &["background", "height"])?)) - (16.0))
                        - (u.number(u.path(this, &["arrow", "height"])?)))
                        / (2.0),
                ),
                Number(8.0),
            ),
        )?;
        u.set(
            u.get(this, "overlay")?,
            "height",
            Number((u.number(u.path(this, &["background", "height"])?)) - (7.0)),
        )?;
        _ = Number(f64::from(u.int(Number(1.0)) as u32));
        let mut member_count = Number(0.0);
        let mut i = Number(0.0);

        while u.compare(
            i,
            u.path(
                u.class("survarium.friends.SquadList")?,
                &["_squadList", "length"],
            )?,
            Comparison::Less,
        ) {
            u.iteration()?;
            member = u.at(
                u.get(u.class("survarium.friends.SquadList")?, "_squadList")?,
                i,
            )?;
            if u.truth(member) {
                member_count = Number(f64::from(
                    u.int(Number((u.number(member_count)) + 1.0)) as u32
                ));
            }

            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        u.set(
            u.class("survarium.controls.PlayerInfo")?,
            "isInSquad",
            Flag(u.compare(member_count, Number(0.0), Comparison::Greater)),
        )?;
        u.set(
            u.class("survarium.controls.PlayerInfo")?,
            "isSquadFull",
            Flag(u.compare(
                member_count,
                u.get(u.class("survarium.friends.SquadList")?, "MAX_SQUAD_MEMBERS")?,
                Comparison::GreaterEqual,
            )),
        )?;
        u.send(this, "onNewIndex", &[])?;
        Ok(Undefined)
    }

    fn on_item_click_callback(u: &dyn Ui, outer: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth({
            let test = u.path(outer, &["$this", "searchComponent", "visible"])?;
            if !u.truth(test) {
                test
            } else {
                Flag(
                    !u.path(outer, &["$this", "searchComponent", "stage"])?
                        .missing(),
                )
            }
        })))
    }

    fn on_item_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scope = u.record(&[("$this", this)]);
        let event = Value::arg(args, 0);
        if u.equals(u.path(this, &["searchComponent", "visible"])?, Flag(true)) {
            u.send(this, "closeComponent", &[])?;
        } else if (!(u.truth(u.get(event, "itemData")?)))
            && (u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "commander")?))
        {
            u.send(
                u.get(this, "searchComponent")?,
                "setFriendsList",
                &[u.send(u.get(this, "_friendsList")?, "getFriendsList", &[])?],
            )?;
            u.set(u.get(this, "searchComponent")?, "visible", Flag(true))?;
            u.send(
                u.class("survarium.controls.Modals")?,
                "open",
                &[
                    u.get(this, "searchComponent")?,
                    Number(0.0),
                    u.get(this, "closeComponent")?,
                    u.bind(scope, on_item_click_callback),
                ],
            )?;
            u.set(
                u.get(this, "searchComponent")?,
                "y",
                u.add(&[
                    u.path(event, &["itemRenderer", "y"])?,
                    Number(4.0),
                    Number(30.0),
                ]),
            )?;
            u.set(
                u.get(this, "stage")?,
                "focus",
                u.path(this, &["searchComponent", "textInput"])?,
            )?;
        }
        Ok(Undefined)
    }

    fn set_squad_player_type(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let player_type = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let weapon_icon = Number(f64::from(u.int(Value::arg(args, 2)) as u32));

        let member = u.at(
            u.get(u.class("survarium.friends.SquadList")?, "_squadList")?,
            slot_index,
        )?;
        if u.truth(member) {
            u.set(member, "type", player_type)?;
            u.set(member, "weapon", weapon_icon)?;
        }
        u.put(u.get(this, "_squadTypes")?, slot_index, player_type)?;
        u.put(u.get(this, "_squadWeapons")?, slot_index, weapon_icon)?;
        u.set(
            u.get(this, "list")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(u.class("survarium.friends.SquadList")?, "_squadList")?],
            )?,
        )?;
        u.send(this, "updateSize", &[])?;
        Ok(Undefined)
    }

    fn set_squad_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let player_id = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        let player_name = u.coerce(Value::arg(args, 2), Kind::String);
        let is_ready = Flag(u.truth(Value::arg(args, 3)));

        let saved_type = Number(f64::from(
            u.int(u.at(u.get(this, "_squadTypes")?, slot_index)?),
        ));
        let saved_weapon = Number(f64::from(
            u.int(u.at(u.get(this, "_squadWeapons")?, slot_index)?),
        ));
        u.put(
            u.get(u.class("survarium.friends.SquadList")?, "_squadList")?,
            slot_index,
            u.record(&[
                ("index", slot_index),
                ("id", player_id),
                ("name", player_name),
                ("ready", is_ready),
                ("type", saved_type),
                ("weapon", saved_weapon),
            ]),
        )?;
        u.set(
            u.get(u.class("survarium.friends.SquadList")?, "_squadList")?,
            "length",
            u.get(u.class("survarium.friends.SquadList")?, "MAX_SQUAD_MEMBERS")?,
        )?;
        u.set(
            u.get(this, "list")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(u.class("survarium.friends.SquadList")?, "_squadList")?],
            )?,
        )?;
        u.send(this, "updateSize", &[])?;
        Ok(Undefined)
    }

    fn remove_squad_player(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let slot_index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        if u.truth(u.at(
            u.get(u.class("survarium.friends.SquadList")?, "_squadList")?,
            slot_index,
        )?) {
            u.put(
                u.get(u.class("survarium.friends.SquadList")?, "_squadList")?,
                slot_index,
                Null,
            )?;
        }
        if u.equals(slot_index, Number(0.0)) {
            u.set(
                u.get(u.class("survarium.friends.SquadList")?, "_squadList")?,
                "length",
                Number(1.0),
            )?;
        }
        u.set(
            u.get(this, "list")?,
            "dataProvider",
            u.construct(
                u.class("scaleform.clik.data.DataProvider")?,
                &[u.get(u.class("survarium.friends.SquadList")?, "_squadList")?],
            )?,
        )?;
        u.send(this, "updateSize", &[])?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "MAX_SQUAD_MEMBERS", Number(2.0))?;
        u.set(this, "_squadList", u.list(&[]))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_squadTypes", u.list(&[]))?;
        u.set(this, "_squadWeapons", u.list(&[]))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        Ok(Undefined)
    }
}

pub mod squad_list_render {
    use super::*;
    pub const SQUAD_LIST_RENDER: Panel = Panel {
        name: "survarium.friends.SquadListRender",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("playerName", Kind::Reference),
            Field("readyText", Kind::Reference),
            Field("iconReady", Kind::Reference),
            Field("leadIcon", Kind::Reference),
            Field("typeIcon", Kind::Reference),
            Field("objectIcon", Kind::Reference),
            Field("readyBack", Kind::Reference),
            Field("tipArea", Kind::Reference),
            Field("statesEmpty", Kind::Reference),
            Method("setData", set_data),
            Method("changeFocus", change_focus),
            Method("configUI", config_ui),
            Method("updateText", update_text),
            Method("getStatePrefixes", get_state_prefixes),
            Method("sendMessage", send_message),
            Method("removeFromSquad", remove_from_squad),
            Method("leaveSquad", leave_squad),
            Method("disbandSquad", disband_squad),
            Method("onClick", on_click),
        ],
        start: None,
        create: Some(build),
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_data = Value::arg(args, 0);
        u.set(this, "data", new_data)?;
        u.send(this, "setState", &[u.get(this, "_state")?])?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn change_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "changeFocus",
            &[],
        )?;
        u.send(this, "setState", &[u.text("out")])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "configUI",
            &[],
        )?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "CLICK")?,
                u.get(this, "onClick")?,
            ],
        )?;
        u.set(this, "displayFocus", Flag(false))?;
        u.set(this, "focusable", Flag(false))?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        u.set(this, "mouseChildren", Flag(true))?;
        u.set(
            u.get(this, "leadIcon")?,
            "visible",
            Flag(u.equals(u.path(this, &["_data", "index"])?, Number(0.0))),
        )?;
        u.set(
            u.get(this, "playerName")?,
            "text",
            u.path(this, &["_data", "name"])?,
        )?;
        u.set(
            u.get(this, "playerName")?,
            "textColor",
            if u.equals(u.path(this, &["_data", "index"])?, Number(0.0)) {
                u.get(u.class("survarium.constants.Colors")?, "PLAYER")?
            } else {
                Number(16777215.0)
            },
        )?;
        u.set(u.get(this, "iconReady")?, "visible", {
            let test = u.path(this, &["_data", "ready"])?;
            if !u.truth(test) {
                test
            } else {
                Flag(!(u.truth(u.path(this, &["leadIcon", "visible"])?)))
            }
        })?;
        u.send(
            u.get(this, "objectIcon")?,
            "gotoAndStop",
            &[u.plus(u.path(this, &["_data", "weapon"])?, Number(1.0))],
        )?;
        if u.truth(u.get(this, "readyBack")?) {
            u.set(
                u.get(this, "readyBack")?,
                "visible",
                u.path(this, &["_data", "ready"])?,
            )?;
        }
        u.set(
            u.get(this, "readyText")?,
            "text",
            if u.truth(u.path(this, &["_data", "ready"])?) {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("ready")],
                )?
            } else {
                u.send(
                    u.class("survarium.data.LocalizationData")?,
                    "getName",
                    &[u.text("not_ready")],
                )?
            },
        )?;
        if (u.truth(u.path(this, &["_data", "ready"])?))
            || (u.truth(u.path(this, &["leadIcon", "visible"])?))
        {
            u.set(
                u.get(this, "readyText")?,
                "x",
                if u.truth(u.path(this, &["leadIcon", "visible"])?) {
                    Number(22.0)
                } else {
                    Number(26.0)
                },
            )?;
        } else {
            u.set(
                u.get(this, "readyText")?,
                "x",
                Number(((79.0) - (u.number(u.path(this, &["readyText", "textWidth"])?))) / (2.0)),
            )?;
        }
        u.set(
            u.get(this, "readyText")?,
            "textColor",
            if u.truth(u.path(this, &["_data", "ready"])?) {
                Number(7959153.0)
            } else {
                Number(3619127.0)
            },
        )?;
        u.set(
            u.get(this, "typeIcon")?,
            "visible",
            Flag(!u.path(this, &["_data", "type"])?.missing()),
        )?;
        u.send(
            u.get(this, "typeIcon")?,
            "gotoAndStop",
            &[u.plus(u.path(this, &["_data", "type"])?, Number(1.0))],
        )?;
        Ok(Undefined)
    }

    fn get_state_prefixes(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_data")?)) {
            return u.get(this, "statesEmpty");
        }
        Ok(if u.truth(u.get(this, "_selected")?) {
            u.get(this, "statesSelected")?
        } else {
            u.get(this, "statesDefault")?
        })
    }

    fn send_message(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let player_name = u.coerce(u.path(this, &["data", "name"])?, Kind::String);
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("start_friend_message"), player_name],
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[u.get(u.class("Event")?, "CONNECT")?, Flag(true)],
            )?],
        )?;
        Ok(Undefined)
    }

    fn remove_from_squad(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("remove_from_squad"), u.path(this, &["data", "id"])?],
        )?;
        Ok(Undefined)
    }

    fn leave_squad(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("leave_squad")],
        )?;
        Ok(Undefined)
    }

    fn disband_squad(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("disband_squad")],
        )?;
        Ok(Undefined)
    }

    fn on_click(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let menu_items: Value;
        if !(u.truth(u.get(this, "data")?)) {
            return Ok(Undefined);
        }
        if u.equals(u.get(event, "buttonIdx")?, Number(1.0)) {
            menu_items = u.list(&[]);
            if !u.equals(
                u.path(this, &["_data", "name"])?,
                u.get(u.class("survarium.controls.PlayerInfo")?, "nickname")?,
            ) {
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
                        ("click_function", u.get(this, "sendMessage")?),
                    ])],
                )?;
            }
            if u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "commander")?) {
                u.send(
                    menu_items,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("disband_squad")],
                            )?,
                        ),
                        ("click_function", u.get(this, "disbandSquad")?),
                    ])],
                )?;
                if !u.equals(u.path(this, &["data", "index"])?, Number(0.0)) {
                    u.send(
                        menu_items,
                        "push",
                        &[u.record(&[
                            (
                                "name",
                                u.send(
                                    u.class("survarium.data.LocalizationData")?,
                                    "getName",
                                    &[u.text("remove_from_squad")],
                                )?,
                            ),
                            ("click_function", u.get(this, "removeFromSquad")?),
                        ])],
                    )?;
                }
                u.send(
                    u.class("survarium.controls.SrvContextMenu")?,
                    "show",
                    &[menu_items, Number(0.0), Number(0.0), this],
                )?;
            } else {
                u.send(
                    menu_items,
                    "push",
                    &[u.record(&[
                        (
                            "name",
                            u.send(
                                u.class("survarium.data.LocalizationData")?,
                                "getName",
                                &[u.text("leave_squad")],
                            )?,
                        ),
                        ("click_function", u.get(this, "leaveSquad")?),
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

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "statesEmpty",
            u.cast(u.list(&[u.text("empty_"), u.text("")]), u.class("Vector")?),
        )?;
        u.base_init(this, "scaleform.clik.controls.ListItemRenderer", &[])?;
        Ok(Undefined)
    }
}
